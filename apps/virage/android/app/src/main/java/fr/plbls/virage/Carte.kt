package fr.plbls.virage

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.AssetManager
import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PointF
import android.graphics.Rect
import android.location.Location
import android.text.TextUtils
import android.view.Gravity
import android.view.animation.LinearInterpolator
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.graphics.ColorUtils
import androidx.core.view.isVisible
import androidx.core.view.postDelayed
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.location.LocationComponentActivationOptions
import org.maplibre.android.location.LocationComponentConstants
import org.maplibre.android.location.LocationComponentOptions
import org.maplibre.android.location.OnCameraTrackingChangedListener
import org.maplibre.android.location.OnLocationCameraTransitionListener
import org.maplibre.android.location.modes.CameraMode
import org.maplibre.android.location.modes.RenderMode
import org.maplibre.android.gestures.StandardScaleGestureDetector
import org.maplibre.android.maps.ImageContent
import org.maplibre.android.maps.ImageStretches
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.expressions.Expression.color
import org.maplibre.android.style.expressions.Expression.eq
import org.maplibre.android.style.expressions.Expression.get
import org.maplibre.android.style.expressions.Expression.interpolate
import org.maplibre.android.style.expressions.Expression.linear
import org.maplibre.android.style.expressions.Expression.literal
import org.maplibre.android.style.expressions.Expression.stop
import org.maplibre.android.style.expressions.Expression.switchCase
import org.maplibre.android.style.expressions.Expression.zoom
import org.maplibre.android.style.layers.FillLayer
import org.maplibre.android.style.layers.Layer
import org.maplibre.android.style.layers.LineLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory.fillColor
import org.maplibre.android.style.layers.PropertyFactory.iconAllowOverlap
import org.maplibre.android.style.layers.PropertyFactory.iconAnchor
import org.maplibre.android.style.layers.PropertyFactory.iconIgnorePlacement
import org.maplibre.android.style.layers.PropertyFactory.iconImage
import org.maplibre.android.style.layers.PropertyFactory.iconOpacity
import org.maplibre.android.style.layers.PropertyFactory.iconPitchAlignment
import org.maplibre.android.style.layers.PropertyFactory.iconRotate
import org.maplibre.android.style.layers.PropertyFactory.iconRotationAlignment
import org.maplibre.android.style.layers.PropertyFactory.iconSize
import org.maplibre.android.style.layers.PropertyFactory.lineCap
import org.maplibre.android.style.layers.PropertyFactory.lineColor
import org.maplibre.android.style.layers.PropertyFactory.lineJoin
import org.maplibre.android.style.layers.PropertyFactory.lineWidth
import org.maplibre.android.style.layers.PropertyFactory.textSize
import org.maplibre.android.style.layers.SymbolLayer
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.Geometry
import org.maplibre.geojson.LineString
import org.maplibre.geojson.Point

private const val ZOOM_SUIVI = 15.0
private const val TRANSITION_MS = 500L
private const val CADRAGE_MS = 1_000L
private const val IMAGES_PAR_S = 34
private const val IMMOBILE_M = 3f
private const val MARGE_CADRAGE_DP = 40
private const val SOURCES_MS = 10_000L
private const val AGRANDI = 1.5f
private const val TRAJETS = "trajets"
private const val CHOISI = "choisi"
private const val FAIT = "fait"
private const val QUEUE = "queue"
private const val POSEE_M = 1.0
private const val PALIER_M = 5_000.0
private const val BORD_DP = 4f
private const val APERCU_MS = 10_000L
private const val ZOOM_ARRIVEE = 12.0
private const val FINE = 0.5f
private const val ROUTES = "routier"
private const val ATTENUATION = 0.5f
private const val BORD_ALERTE_DP = 2f
private const val BORD_NUIT = 0xFF1D1A2E.toInt()
private const val BORD_JOUR = 0xFFFFFDFB.toInt()
private const val PALEUR_PERDU = 0.45f
private val LARGEURS = listOf(12 to 6f, 14 to 8f, 15 to 10f, 16 to 14f, 17 to 20f)
private const val ALERTES = "alertes"
private const val DEBUTS = "alertes-debuts"
private const val NATURE = "nature"
private const val ARRIVEE = "arrivee"
private const val DRAPEAU_MS = 200L
private const val DRAPEAU_DEBUT = 0.4f
private const val POINTS_ANIMES = 400
private const val FLECHE = "fleche"
private const val CAP_GPS = "mapbox-property-gps-bearing"
private const val PAS_DEGRES = 3
private val FRANCE = LatLng(46.6, 2.4)

private class Dessin(val fleche: Fleche, val cap: Int, val inclinaison: Int, val image: Bitmap)

private fun largeur(facteur: Float = 1f, ajout: Float = 0f) =
  lineWidth(interpolate(linear(), zoom(), *LARGEURS.map { (zoom, dp) -> stop(zoom, dp * facteur + ajout) }.toTypedArray()))

private fun largeurSelonLeChoix(ajout: Float) = lineWidth(
  interpolate(
    linear(), zoom(),
    *LARGEURS.map { (zoom, dp) -> stop(zoom, switchCase(get(CHOISI), literal(dp + ajout), literal(dp * FINE + ajout))) }.toTypedArray(),
  ),
)

private fun couleurDeRoute(couche: Layer) = when {
  couche is LineLayer && couche.sourceLayer.startsWith(ROUTES) -> couche.lineColorAsInt
  couche is FillLayer && couche.sourceLayer.startsWith(ROUTES) -> couche.fillColorAsInt
  else -> null
}

private fun pas(angle: Float) = (angle / PAS_DEGRES).roundToInt() * PAS_DEGRES % 360

fun fichierStyle(sombre: Boolean) = if (sombre) "virage-nuit.json" else "virage-jour.json"

fun lireStyle(assets: AssetManager, sombre: Boolean) =
  assets.open(fichierStyle(sombre)).bufferedReader().use { it.readText() }.replace("geopf://", "${BuildConfig.GEOPF_URL}/")

class Carte(private val contexte: Context, cycle: Lifecycle, private var sombre: Boolean, private val tailles: Tailles = TELEPHONE) : DefaultLifecycleObserver {
  private val carte = MapView(
    contexte,
    MapLibreMapOptions.createFromAttributes(contexte)
      .textureMode(true)
      .attributionEnabled(false)
      .logoEnabled(false)
      .foregroundLoadColor(contexte.getColor(if (sombre) R.color.violet_nuit else R.color.papier))
      .camera(CameraPosition.Builder().target(FRANCE).zoom(5.0).build()),
  )
  private val attribution = TextView(contexte).apply {
    textSize = 11f
    setText(R.string.attribution)
    setPadding(12, 4, 12, 4)
  }
  private val rue = TextView(contexte).apply {
    textSize = tailles.rue
    typeface = contexte.resources.getFont(R.font.bricolage)
    maxLines = tailles.lignesRue
    gravity = Gravity.CENTER
    ellipsize = TextUtils.TruncateAt.END
    habiller(tailles.habit)
    setPadding(16.dp, 6.dp, 16.dp, 6.dp)
    isVisible = false
  }
  private var grandsNoms = false
  private val bord get() = if (sombre) BORD_NUIT else BORD_JOUR
  private var moteur: MapLibreMap? = null
  private var routes: List<Pair<Layer, Int>> = emptyList()
  private var attenuees = false
  private var trajets: List<Trajet> = emptyList()
  private var choisi = 0
  private var guide = false
  private var suivie: Ligne? = null
  private var palier = 0.0
  private var fait: List<Point> = emptyList()
  private var queue: List<Point> = emptyList()
  private var acquis = 0.0
  private var montre = 0.0
  private var avance = false
  private var glissement: ValueAnimator? = null
  private var trait: ValueAnimator? = null
  private var perdue = false
  private var arrivee: Lieu? = null
  private var alertes: List<Alerte> = emptyList()
  private var marges = Rect()
  private var suite: List<Pair<Double, Double>> = emptyList()
  private var cadrage: Vue? = null
  private var zoomChoisi = false
  private var recentrages = 0
  private var fleche: Fleche? = null
  private var dessin: Dessin? = null
  private var enDessin = false
  private var posee: Location? = null
  private var apercu: Runnable? = null
  private val etiquettes = Etiquettes(contexte, tailles)
  private val deplacee = MutableStateFlow(false)
  val ecartee = deplacee.asStateFlow()
  var derniere: Location? = null
    private set

  val vue = FrameLayout(contexte).apply {
    addView(carte)
    addView(attribution, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.START))
    addView(rue, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL))
  }

  init {
    carte.onCreate(null)
    carte.getMapAsync {
      moteur = it
      it.uiSettings.isCompassEnabled = false
      it.addOnCameraMoveListener(::redessiner)
      it.addOnCameraMoveStartedListener { raison -> if (raison == MapLibreMap.OnCameraMoveStartedListener.REASON_API_GESTURE) garderLaVue() }
      it.addOnScaleListener(
        object : MapLibreMap.OnScaleListener {
          override fun onScaleBegin(geste: StandardScaleGestureDetector) {
            zoomChoisi = true
            deplacee.value = true
          }

          override fun onScale(geste: StandardScaleGestureDetector) = Unit

          override fun onScaleEnd(geste: StandardScaleGestureDetector) = Unit
        },
      )
      it.locationComponent.addOnCameraTrackingChangedListener(
        object : OnCameraTrackingChangedListener {
          override fun onCameraTrackingDismissed() {
            deplacee.value = true
          }

          override fun onCameraTrackingChanged(mode: Int) = Unit
        },
      )
      appliquerStyle(sombre)
    }
    cycle.addObserver(this)
    attribution.postDelayed(SOURCES_MS) { attribution.isVisible = false }
  }

  fun appliquerStyle(sombre: Boolean) {
    this.sombre = sombre
    grandsNoms = contexte.virage.reglages[Reglage.GRANDS_NOMS]
    attribution.setTextColor(if (sombre) 0xFFF4F0FA.toInt() else 0xFF3D3833.toInt())
    attribution.setBackgroundColor(if (sombre) 0xB3191728.toInt() else 0xB3FFFDFB.toInt())
    moteur?.setStyle(Style.Builder().fromJson(lireStyle(contexte.assets, sombre))) { style ->
      poserCartouches(style)
      if (grandsNoms) agrandirLesNoms(style)
      routes = if (sombre) style.layers.mapNotNull { couche -> couleurDeRoute(couche)?.takeIf { it != BORD_NUIT }?.let { couche to it } } else emptyList()
      attenuees = false
      dessinerTrajets(style)
      dessinerAlertes(style)
      dessinerArrivee(style)
      etiquettes.dessiner(style)
      activerPosition(style)
    }
  }

  private fun agrandirLesNoms(style: Style) = style.layers.filterIsInstance<SymbolLayer>().filter { it.sourceLayer.startsWith("toponyme_routier") }
    .forEach { couche -> couche.textSize.value?.let { couche.setProperties(textSize(it * AGRANDI)) } }

  private fun poserCartouches(style: Style) {
    val ecran = contexte.resources.displayMetrics
    fun px(dp: Float) = dp * ecran.density
    val pinceau = Paint(Paint.ANTI_ALIAS_FLAG)
    listOf("cartouche-rouge" to contexte.getColor(R.color.rouge), "cartouche-jaune" to (if (sombre) 0xFFE8CB4A else 0xFFFFDE4A).toInt()).forEach { (nom, fond) ->
      val dessin = Bitmap.createBitmap(px(20f).toInt(), px(16f).toInt(), Bitmap.Config.ARGB_8888).also { it.density = ecran.densityDpi }
      Canvas(dessin).apply {
        scale(ecran.density, ecran.density)
        drawRoundRect(0f, 0f, 20f, 16f, 4f, 4f, pinceau.apply { color = Color.WHITE })
        drawRoundRect(1.5f, 1.5f, 18.5f, 14.5f, 2.5f, 2.5f, pinceau.apply { color = fond })
      }
      val cadre = ImageContent(px(5f), px(1.5f), px(15f), px(14.5f))
      style.addImage(nom, dessin, listOf(ImageStretches(px(5f), px(15f))), listOf(ImageStretches(px(5f), px(11f))), cadre)
    }
  }

  fun nommerRue(nom: String) {
    rue.isVisible = nom.isNotEmpty()
    rue.text = nom
  }

  private val Int.dp get() = (this * contexte.resources.displayMetrics.density).toInt()

  @SuppressLint("MissingPermission")
  private fun activerPosition(style: Style) {
    val position = moteur?.locationComponent ?: return
    val connue = derniere ?: return
    if (!contexte.positionAutorisee()) return
    val suivi = !position.isLocationComponentActivated || position.cameraMode != CameraMode.NONE
    val fleche = contexte.virage.reglages.fleche
    this.fleche = fleche
    dessin?.takeIf { it.fleche == fleche }?.let { style.addImage(FLECHE, it.image) }
    val taille = Resources.getSystem().displayMetrics.density / contexte.resources.displayMetrics.density
    position.activateLocationComponent(
      LocationComponentActivationOptions.builder(contexte, style)
        .useDefaultLocationEngine(false)
        .locationComponentOptions(
          LocationComponentOptions.builder(contexte)
            .gpsName(FLECHE)
            .maxZoomIconScale(taille)
            .minZoomIconScale(taille * 0.6f)
            .accuracyColor(fleche.teinte.couleur)
            .enableStaleState(false)
            .build(),
        )
        .build(),
    )
    position.setMaxAnimationFps(IMAGES_PAR_S)
    position.isLocationComponentEnabled = true
    position.renderMode = RenderMode.GPS
    val aPlat = fleche.forme == Forme.IMAGE
    style.getLayer(LocationComponentConstants.FOREGROUND_LAYER)?.setProperties(
      if (aPlat) iconRotate(get(CAP_GPS)) else iconRotate(0f),
      iconRotationAlignment(if (aPlat) Property.ICON_ROTATION_ALIGNMENT_MAP else Property.ICON_ROTATION_ALIGNMENT_VIEWPORT),
      iconPitchAlignment(if (aPlat) Property.ICON_PITCH_ALIGNMENT_MAP else Property.ICON_PITCH_ALIGNMENT_VIEWPORT),
    )
    palir(style)
    position.forceLocationUpdate(connue)
    posee = connue
    avance = true
    if (suivi) recentrer()
    redessiner()
  }

  private fun palir(style: Style) {
    style.getLayer(LocationComponentConstants.FOREGROUND_LAYER)?.setProperties(iconOpacity(if (perdue) PALEUR_PERDU else 1f))
  }

  private fun redessiner() {
    val fleche = fleche ?: return
    val camera = moteur?.cameraPosition ?: return
    val aPlat = fleche.forme == Forme.IMAGE
    val cap = if (aPlat || suit()) 0 else pas((derniere?.bearing ?: 0f) - camera.bearing.toFloat())
    val inclinaison = if (aPlat) 0 else pas(camera.tilt.toFloat())
    if (enDessin || dessin?.let { it.fleche == fleche && it.cap == cap && it.inclinaison == inclinaison } == true) return
    enDessin = true
    contexte.virage.portee.launch {
      val image = withContext(Dispatchers.Default) { contexte.dessiner(fleche, cap.toFloat(), inclinaison.toFloat()) }
      enDessin = false
      dessin = Dessin(fleche, cap, inclinaison, image)
      moteur?.style?.takeIf { fleche == this@Carte.fleche }?.addImage(FLECHE, image)
      redessiner()
    }
  }

  fun tracer(trajets: List<Trajet>, choisi: Int = 0, retard: Long? = null): Boolean {
    val nouveaux = trajets != this.trajets
    if (!nouveaux && choisi == this.choisi) return false
    trait?.cancel()
    val memeTrace = suivie != null && trajets.getOrNull(choisi)?.trace === suivie?.points
    this.trajets = trajets
    this.choisi = choisi
    if (memeTrace) {
      moteur?.style?.let(::dessinerTrajets)
      return nouveaux
    }
    glissement?.cancel()
    suivie = null
    palier = 0.0
    fait = emptyList()
    queue = emptyList()
    if (retard != null && trajets.isNotEmpty() && trajets.all { it.trace.size > 1 }) surligner(retard) else moteur?.style?.let(::dessinerTrajets)
    dessinerFait()
    dessinerQueue()
    return nouveaux
  }

  private fun surligner(retard: Long) {
    attenuerLesRoutes()
    val allegees = trajets.map { alleger(it.trace, POINTS_ANIMES) }
    val ligne = Ligne(allegees[choisi])
    trait = animer(TRACE_MS, TRACER, retard) { part ->
      val style = moteur?.style ?: return@animer
      if (part == 1f) return@animer dessinerTrajets(style)
      val traces = allegees.map { tronconner(it, false) } + if (part > 0) listOf(tronconner(ligne.entre(0.0, part * ligne.longueur), true)) else emptyList()
      style.getSourceAs<GeoJsonSource>(TRAJETS)?.setGeoJson(FeatureCollection.fromFeatures(traces))
    }
  }

  private fun tronconner(trace: List<Point>, choisi: Boolean) =
    Feature.fromGeometry(LineString.fromLngLats(trace)).apply { addBooleanProperty(CHOISI, choisi) }

  private fun attenuerLesRoutes() {
    if (attenuees == trajets.isNotEmpty()) return
    attenuees = !attenuees
    val fond = contexte.getColor(R.color.violet_nuit)
    routes.forEach { (couche, couleur) ->
      val voulue = if (attenuees) ColorUtils.blendARGB(couleur, fond, ATTENUATION) else couleur
      couche.setProperties(if (couche is LineLayer) lineColor(voulue) else fillColor(voulue))
    }
  }

  private fun dessinerTrajets(style: Style) {
    attenuerLesRoutes()
    val lignes = FeatureCollection.fromFeatures(
      trajets.withIndex().sortedBy { it.index == choisi }.flatMap { (indice, trajet) ->
        val ligne = suivie.takeIf { indice == choisi && palier > 0 }
        val traces = if (ligne == null) listOf(trajet.trace to (indice == choisi))
        else listOf(ligne.entre(0.0, palier) to false, ligne.entre(palier, ligne.longueur) to true)
        traces.map { (trace, rose) -> tronconner(trace, rose) }
      },
    )
    style.getSourceAs<GeoJsonSource>(TRAJETS)?.let {
      it.setGeoJson(lignes)
      return
    }
    style.addSource(GeoJsonSource(TRAJETS, lignes))
    val (rose, gris) = (if (sombre) listOf(0xFFF6C6D6, 0xFFA9A097) else listOf(0xFFB5446B, 0xFF8C837B)).map { it.toInt() }
    val textes = style.layers.first { it is SymbolLayer }.id
    listOf("$TRAJETS-bord" to BORD_DP, TRAJETS to 0f).forEach { (nom, ajout) ->
      val couleur = if (nom == TRAJETS) switchCase(get(CHOISI), color(rose), color(gris)) else color(bord)
      style.addLayerBelow(
        LineLayer(nom, TRAJETS).withProperties(
          lineColor(couleur), largeurSelonLeChoix(ajout), lineCap(Property.LINE_CAP_ROUND), lineJoin(Property.LINE_JOIN_ROUND),
        ),
        textes,
      )
    }
    listOf(FAIT to fait, QUEUE to queue).forEach { (nom, points) -> style.addSource(GeoJsonSource(nom, LineString.fromLngLats(points))) }
    val bords = listOf(FAIT, QUEUE).map { LineLayer("$it-bord", it).withProperties(lineColor(bord), largeur(ajout = BORD_DP)) }
    val traits = listOf(FAIT, QUEUE).map { LineLayer(it, it).withProperties(lineColor(gris), largeur(FINE)) }
    (bords + traits).forEach { style.addLayerBelow(it.withProperties(lineJoin(Property.LINE_JOIN_ROUND)), textes) }
  }

  private fun dessinerFait() = moteur?.style?.getSourceAs<GeoJsonSource>(FAIT)?.setGeoJson(LineString.fromLngLats(fait))

  private fun dessinerQueue() = moteur?.style?.getSourceAs<GeoJsonSource>(QUEUE)?.setGeoJson(LineString.fromLngLats(queue))

  private fun Ligne.sousLaFleche(parcouru: Double): Double {
    val fleche = derniere ?: return parcouru
    val (ecart, lieu) = projeter(fleche.latitude, fleche.longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru)
    return if (ecart < POSEE_M) lieu else parcouru
  }

  fun parcourir(ligne: Ligne?, parcouru: Double) {
    val suivie = ligne?.takeIf { guide && it.points === trajets.getOrNull(choisi)?.trace }
    val nouvelle = suivie !== this.suivie
    if (!nouvelle && (suivie == null || !avance)) return
    val metres = suivie?.sousLaFleche(parcouru) ?: 0.0
    glissement?.cancel()
    if (!nouvelle && metres == montre) return
    if (nouvelle) montre = metres
    val fin = min(montre, metres)
    val debut = if (nouvelle) fin else min(acquis, fin)
    val palier = if (suivie == null) 0.0 else floor(fin / PALIER_M) * PALIER_M
    val change = nouvelle || palier != this.palier
    this.suivie = suivie
    this.palier = palier
    acquis = fin
    fait = suivie?.entre((palier - PALIER_M).coerceAtLeast(0.0), fin).orEmpty()
    if (change) moteur?.style?.let(::dessinerTrajets)
    dessinerFait()
    if (suivie == null) {
      queue = emptyList()
      dessinerQueue()
    } else {
      allonger(Ligne(suivie.entre(debut, maxOf(montre, metres))), debut, metres)
    }
  }

  private fun allonger(bout: Ligne, debut: Double, metres: Double) {
    var dessine = 0L
    glissement = ValueAnimator.ofFloat((montre - debut).toFloat(), (metres - debut).toFloat()).apply {
      duration = moteur?.locationComponent?.takeIf { it.isLocationComponentActivated }?.userLocationAnimationDuration ?: 0
      interpolator = LinearInterpolator()
      addUpdateListener {
        if (it.animatedFraction < 1f && it.currentPlayTime - dessine < 1000 / IMAGES_PAR_S) return@addUpdateListener
        dessine = it.currentPlayTime
        val atteint = it.animatedValue as Float
        montre = if (it.animatedFraction < 1f) debut + atteint else metres
        queue = bout.entre(0.0, atteint.toDouble())
        dessinerQueue()
      }
      start()
    }
  }

  fun arriver(lieu: Lieu?) {
    if (lieu == arrivee) return
    arrivee = lieu
    moteur?.style?.let(::dessinerArrivee)
  }

  fun viser(lieu: Lieu): Boolean {
    val deplace = arrivee?.memeEndroit(lieu) != true
    return (lieu != arrivee).also {
      arriver(lieu)
      if (deplace) animer(DRAPEAU_MS, POSER) { part ->
        moteur?.style?.getLayer(ARRIVEE)?.setProperties(iconSize(DRAPEAU_DEBUT + (1 - DRAPEAU_DEBUT) * part), iconOpacity(part))
      }
    }
  }

  fun etiqueter(liste: List<Etiquette?>): Boolean = etiquettes.changer(liste, moteur?.style)

  fun comparer(offre: Proposition?) {
    if (offre == null || offre.quitte.isEmpty() || !suit()) return rendreLaVue()
    garderLaVue()
    cadrer(autour(offre.quitte))
    apercu = vue.postDelayed(APERCU_MS, action = ::rendreLaVue)
  }

  fun autour(points: List<Point>) = points + listOfNotNull(derniere?.let { Point.fromLngLat(it.longitude, it.latitude) })

  private fun garderLaVue() {
    apercu?.let(vue::removeCallbacks)
    apercu = null
  }

  private fun rendreLaVue() {
    if (apercu != null) recentrer()
  }

  fun auToucher(faire: (Int) -> Unit) = carte.getMapAsync {
    it.addOnMapClickListener { point ->
      val tolerance = it.projection.getMetersPerPixelAtLatitude(point.latitude) * DOIGT_DP * contexte.resources.displayMetrics.density
      val touche = etiquettes.touchee(it, it.projection.toScreenLocation(point))
        ?: if (guide) null else trajetTouche(trajets, choisi, point.latitude, point.longitude, tolerance)
      touche?.let(faire)
      touche != null
    }
  }

  private fun dessinerArrivee(style: Style) {
    val points = FeatureCollection.fromFeatures(listOfNotNull(arrivee).map { Feature.fromGeometry(Point.fromLngLat(it.longitude, it.latitude)) })
    style.getSourceAs<GeoJsonSource>(ARRIVEE)?.let {
      it.setGeoJson(points)
      return
    }
    style.addSource(GeoJsonSource(ARRIVEE, points))
    contexte.getDrawable(R.drawable.arrivee)?.let { style.addImage(ARRIVEE, it) }
    style.addLayer(
      SymbolLayer(ARRIVEE, ARRIVEE).withProperties(
        iconImage(ARRIVEE), iconAnchor(Property.ICON_ANCHOR_BOTTOM), iconAllowOverlap(true), iconIgnorePlacement(true),
      ),
    )
  }

  fun auAppuiLong(faire: (LatLng) -> Unit) = carte.getMapAsync {
    it.addOnMapLongClickListener { point ->
      faire(point)
      true
    }
  }

  fun lieuEn(x: Float, y: Float): LatLng? = moteur?.projection?.fromScreenLocation(PointF(x, y))

  fun signaler(alertes: List<Alerte>) {
    if (alertes == this.alertes) return
    this.alertes = alertes
    moteur?.style?.let(::dessinerAlertes)
  }

  private fun dessinerAlertes(style: Style) {
    val rangees = alertes.sortedBy { it.genre == ZONE }
    fun marquer(alerte: Alerte, forme: Geometry) = Feature.fromGeometry(forme).apply { addStringProperty(NATURE, nature(alerte.genre).name) }
    val lignes = FeatureCollection.fromFeatures(rangees.filter { it.points.size > 1 }.map { marquer(it, LineString.fromLngLats(it.points)) })
    val debuts = FeatureCollection.fromFeatures(rangees.asReversed().map { marquer(it, it.points.first()) })
    style.getSourceAs<GeoJsonSource>(ALERTES)?.let {
      it.setGeoJson(lignes)
      style.getSourceAs<GeoJsonSource>(DEBUTS)?.setGeoJson(debuts)
      return
    }
    style.addSource(GeoJsonSource(ALERTES, lignes))
    style.addSource(GeoJsonSource(DEBUTS, debuts))
    Nature.entries.forEach { style.addImage(it.name, contexte.pastille(it)) }
    val zone = eq(get(NATURE), literal(Nature.ZONE_DANGER.name))
    val couleur = switchCase(zone, color(contexte.getColor(R.color.zone)), color(contexte.getColor(R.color.signal)))
    val textes = style.layers.first { it is SymbolLayer }.id
    val traits = listOf("$ALERTES-bord" to color(bord), ALERTES to couleur)
    traits.forEach { (nom, teinte) ->
      style.addLayerBelow(
        LineLayer(nom, ALERTES).withProperties(
          lineColor(teinte), largeur(0.7f, if (nom == ALERTES) 0f else BORD_ALERTE_DP), lineCap(Property.LINE_CAP_ROUND), lineJoin(Property.LINE_JOIN_ROUND),
        ),
        textes,
      )
    }
    style.addLayer(SymbolLayer(DEBUTS, DEBUTS).withProperties(iconImage(get(NATURE))).apply { minZoom = 9f })
  }

  fun cadrer(points: List<Point> = trajets.flatMap(Trajet::trace)) = carte.getMapAsync { moteur ->
    val but = arrivee?.let { LatLng(it.latitude, it.longitude) }
    val lieux = points.map { LatLng(it.latitude(), it.longitude()) }.ifEmpty { listOfNotNull(derniere?.let { LatLng(it.latitude, it.longitude) }, but) }.distinct()
    if (lieux.isEmpty()) return@getMapAsync
    if (moteur.locationComponent.isLocationComponentActivated) moteur.locationComponent.cameraMode = CameraMode.NONE
    if (lieux.size == 1) return@getMapAsync moteur.animateCamera(CameraUpdateFactory.newLatLngZoom(lieux.first(), ZOOM_ARRIVEE))
    val zone = LatLngBounds.Builder().includes(lieux).build()
    val marge = (MARGE_CADRAGE_DP * contexte.resources.displayMetrics.density).toInt()
    moteur.animateCamera(CameraUpdateFactory.newLatLngBounds(zone, 0.0, 0.0, marges.left + marge, marges.top + marge, marges.right + marge, marges.bottom + marge))
  }

  fun placer(position: Location) {
    derniere = position
    avance = false
    if (perdue != contexte.virage.gpsPerdu.value) {
      perdue = !perdue
      moteur?.style?.let(::palir)
    }
    if (grandsNoms != contexte.virage.reglages[Reglage.GRANDS_NOMS]) appliquerStyle(sombre)
    redessiner()
    val composant = moteur?.locationComponent ?: return
    if (!composant.isLocationComponentActivated || fleche != contexte.virage.reglages.fleche) {
      moteur?.style?.let(::activerPosition)
    } else if (position.speed >= ARRET_VITESSE || posee?.let { it.distanceTo(position) < IMMOBILE_M } != true) {
      composant.forceLocationUpdate(position)
      posee = position
      avance = true
    }
  }

  fun guider(actif: Boolean) {
    if (actif == guide) return
    guide = actif
    recentrer()
  }

  fun suit() = moteur?.locationComponent?.run { isLocationComponentActivated && cameraMode != CameraMode.NONE } == true

  private fun calculerVue(): Vue? {
    val position = derniere?.takeIf { guide && suite.isNotEmpty() && vue.height > 0 } ?: return null
    val zone = Zone(marges.left, marges.top, vue.width - marges.right, vue.height - marges.bottom)
    return cadrer(suite, zone, vue.height, position.latitude, contexte.resources.displayMetrics.density)
  }

  fun montrerLaSuite(suite: List<Pair<Double, Double>>) {
    this.suite = suite
    if (zoomChoisi || !suit()) return
    val nouveau = calculerVue()?.takeIf { it.differe(cadrage, vue.width) } ?: return
    cadrage = nouveau
    val composant = moteur?.locationComponent ?: return
    composant.zoomWhileTracking(nouveau.zoom, CADRAGE_MS)
    composant.paddingWhileTracking(
      nouveau.marges(vue.width, vue.height), CADRAGE_MS,
      object : MapLibreMap.CancelableCallback {
        override fun onCancel() {
          if (cadrage === nouveau) cadrage = null
        }

        override fun onFinish() = Unit
      },
    )
  }

  fun recentrer() {
    garderLaVue()
    val composant = moteur?.locationComponent?.takeIf { it.isLocationComponentActivated } ?: return
    zoomChoisi = false
    cadrage = calculerVue()
    appliquerMarges()
    composant.cameraMode = CameraMode.NONE
    composant.setCameraMode(CameraMode.TRACKING_GPS, TRANSITION_MS, cadrage?.zoom ?: if (guide) ZOOM_GUIDE else ZOOM_SUIVI, null, if (guide) INCLINAISON else 0.0, reprendre(++recentrages))
    deplacee.value = false
  }

  private fun reprendre(recentrage: Int) = object : OnLocationCameraTransitionListener {
    override fun onLocationCameraTransitionFinished(mode: Int) = Unit

    override fun onLocationCameraTransitionCanceled(mode: Int) {
      if (recentrage == recentrages && !zoomChoisi && suit()) recentrer()
    }
  }

  fun zoomer(pas: Double) {
    garderLaVue()
    val moteur = moteur ?: return
    val composant = moteur.locationComponent
    if (suit()) {
      zoomChoisi = true
      composant.zoomWhileTracking(moteur.cameraPosition.zoom + pas)
    } else {
      moteur.animateCamera(CameraUpdateFactory.zoomBy(pas))
    }
  }

  fun glisser(x: Float, y: Float) {
    garderLaVue()
    val moteur = moteur ?: return
    if (moteur.locationComponent.isLocationComponentActivated) moteur.locationComponent.cameraMode = CameraMode.NONE
    moteur.scrollBy(-x, -y)
  }

  private fun appliquerMarges() {
    val (gauche, haut, droite, bas) = cadrage?.marges(vue.width, vue.height)
      ?: doubleArrayOf(marges.left.toDouble(), marges.top.toDouble(), marges.right.toDouble(), marges.bottom.toDouble())
    moteur?.moveCamera(CameraUpdateFactory.paddingTo(gauche, haut, droite, bas))
  }

  fun marges(zone: Rect, largeur: Int, hauteur: Int) {
    vue.post {
      val nouvelles = Rect(zone.left, zone.top, largeur - zone.right, hauteur - zone.bottom)
      if (nouvelles != marges) {
        marges = nouvelles
        carte.getMapAsync { if (suit()) recentrer() else appliquerMarges() }
      }
      val largeurRue = (zone.width() - 2 * tailles.cotesRue.dp).coerceAtLeast(tailles.largeurRue.dp)
      if (largeurRue != rue.maxWidth) rue.maxWidth = largeurRue
      rue.translationX = zone.exactCenterX() - largeur / 2f
      rue.translationY = (zone.bottom - hauteur - tailles.hausseRue.dp).toFloat()
      attribution.translationX = zone.left.toFloat()
      attribution.translationY = (zone.bottom - hauteur).toFloat()
    }
  }

  override fun onStart(owner: LifecycleOwner) = carte.onStart()

  override fun onResume(owner: LifecycleOwner) = carte.onResume()

  override fun onPause(owner: LifecycleOwner) = carte.onPause()

  override fun onStop(owner: LifecycleOwner) = carte.onStop()

  override fun onDestroy(owner: LifecycleOwner) {
    moteur = null
    carte.onDestroy()
  }
}
