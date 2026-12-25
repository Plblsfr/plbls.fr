package fr.plbls.virage

import android.Manifest
import android.app.Presentation
import android.graphics.Rect
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.location.Location
import android.os.SystemClock
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.car.app.AppManager
import androidx.car.app.CarContext
import androidx.car.app.CarToast
import androidx.car.app.Screen
import androidx.car.app.SurfaceCallback
import androidx.car.app.SurfaceContainer
import androidx.car.app.model.Action
import androidx.car.app.model.ActionStrip
import androidx.car.app.model.CarColor
import androidx.car.app.model.Alert
import androidx.car.app.model.AlertCallback
import androidx.car.app.model.CarIcon
import androidx.car.app.model.CarText
import androidx.car.app.model.DateTimeWithZone
import androidx.car.app.model.Distance
import androidx.car.app.model.MessageTemplate
import androidx.car.app.model.ParkedOnlyOnClickListener
import androidx.car.app.model.Template
import androidx.car.app.navigation.NavigationManager
import androidx.car.app.navigation.NavigationManagerCallback
import androidx.car.app.navigation.model.Destination
import androidx.car.app.navigation.model.Maneuver
import androidx.car.app.navigation.model.MessageInfo
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.car.app.navigation.model.NavigationTemplate.NavigationInfo
import androidx.car.app.navigation.model.RoutingInfo
import androidx.car.app.navigation.model.Step
import androidx.car.app.navigation.model.TravelEstimate
import androidx.car.app.navigation.model.Trip
import androidx.car.app.versioning.CarAppApiLevels
import androidx.core.graphics.drawable.IconCompat
import androidx.core.view.isVisible
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import java.util.TimeZone
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

private const val SIGNAL_MS = 5_000L
private const val SIGNAL_OUBLI_MS = 5 * 60_000L
private const val OFFRE = 1
private const val VISEE = 2
private const val REPRISE = 3
private const val OFFRE_MS = 10_000L
private const val MARGE_DP = 12
private const val SIGNE_DP = 28
private const val ECART_SIGNE_DP = 10

class EcranVoiture(contexte: CarContext, seance: Lifecycle? = null) : Screen(contexte), SurfaceCallback, DefaultLifecycleObserver {
  private val carte = Carte(contexte, seance ?: lifecycle, contexte.isDarkMode, VOITURE)
  private var affichage: VirtualDisplay? = null
  private var fenetre: Presentation? = null
  private var largeur = 0
  private var hauteur = 0
  private var suivi: Job? = null
  private var localise = false
  private var deplacee = false
  private var visee: Job? = null
  private var vise: Lieu? = null
  private var apercu: Apercu? = null
  private var acces: Job? = null
  private var navigue = false
  private var ecarte = false
  private var offerte: EnRoute? = null
  private val signalees = mutableMapOf<String, Long>()
  private var finSignal = 0L
  private val cadran = Cadran(contexte, tailles = VOITURE).apply { gravity = Gravity.END }
  private val etiquette = contexte.pilule(VOITURE).apply {
    setBackgroundResource(R.drawable.carre)
    compoundDrawablePadding = (ECART_SIGNE_DP * resources.displayMetrics.density).roundToInt()
    fontFeatureSettings = "tnum"
  }
  private val bandeau = Bandeau(contexte)
  private val coin = LinearLayout(contexte).apply {
    orientation = LinearLayout.VERTICAL
    gravity = Gravity.END
    clipChildren = false
    addView(etiquette, LinearLayout.LayoutParams(-2, -2).apply { bottomMargin = (MARGE_DP * resources.displayMetrics.density).roundToInt() })
    addView(cadran, LinearLayout.LayoutParams(-2, -2))
  }

  init {
    carte.vue.clipChildren = false
    carte.vue.addView(coin, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.END))
    carte.vue.addView(bandeau, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.START))
    lifecycle.addObserver(this)
    contexte.getCarService(AppManager::class.java).setSurfaceCallback(this)
    contexte.getCarService(NavigationManager::class.java).setNavigationManagerCallback(
      object : NavigationManagerCallback {
        override fun onStopNavigation() {
          ecarte = true
          ServiceTrajet.arreter(carContext)
        }
      },
    )
    lifecycleScope.launch { carContext.virage.run { combine(enRoute, apercu, proposition, ::Triple) }.collect { (route, vu, offre) -> tracer(route, vu, offre) } }
  }

  override fun onStart(owner: LifecycleOwner) {
    ecarte = false
    deplacee = false
    if (suivi != null) veiller()
    suivre()
    if (acces != null) return
    acces = lifecycleScope.launch {
      carContext.virage.acces.collect {
        if (suivi != null) veiller()
        suivre()
        invalidate()
      }
    }
  }

  private fun veiller() {
    if (!ecarte && carContext.virage.session.connecte.value && !ServiceTrajet.enCours.value) ServiceTrajet.demarrer(carContext)
  }

  private fun suivre() {
    if (suivi != null || !carContext.positionAutorisee() || !carContext.virage.accessible()) return
    carContext.virage.enVoiture = true
    suivi = lifecycleScope.launch {
      launch { ServiceTrajet.enCours.collect { veiller() } }
      launch { ServiceTrajet.refus.collect { invalidate() } }
      launch { carContext.virage.voix.absente.collect { if (it) CarToast.makeText(carContext, R.string.voix_absente, CarToast.LENGTH_LONG).show() } }
      launch { lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { carContext.virage.aReprendre().collect(::offrirReprise) } }
      launch { carContext.virage.gpsPerdu.collect { invalidate() } }
      launch { lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { carContext.virage.suivreMusique(bandeau::montrer) } }
      launch { carContext.virage.atteinte.collect { planter() } }
      launch { carContext.virage.guidage.collect(::annoncer) }
      launch { carContext.virage.proche.collect(::alerter) }
      launch { carContext.virage.proposition.collect { if (it != null) proposer(it) } }
      launch { carContext.virage.voix.muette.collect { invalidate() } }
      carContext.virage.positions.collect(::placer)
    }
  }

  private fun tracer(route: EnRoute?, vu: Apercu?, offre: Proposition?) {
    val choix = vu?.takeIf { it.trajets.isNotEmpty() }
    val choisissait = apercu != null
    apercu = choix
    if (route != null) {
      ecarte = false
      visee?.cancel()
      vise = null
    }
    carte.tracer(choix?.trajets ?: listOfNotNull(route?.trajet, offre?.route?.trajet), choix?.choisi ?: 0)
    carte.etiqueter(if (choix != null) etiqueter(choix.trajets, choix.choisi) else carContext.etiqueterOffre(offre))
    planter()
    carte.guider(route != null && choix == null)
    when {
      choix != null -> carte.cadrer()
      choisissait && route == null -> carte.recentrer()
      else -> carte.comparer(offre)
    }
  }

  private fun viser(lieu: Lieu?) {
    vise = lieu
    planter()
  }

  private fun planter() = carte.arriver(carContext.virage.run { apercu.value?.arrivee ?: vise ?: drapeau })

  fun placer(position: Location) {
    carte.placer(carContext.virage.surLaRoute(position))
    carte.parcourir(carContext.virage.suivie, carContext.virage.parcouru)
    carte.montrerLaSuite(carContext.virage.suiteDuTrajet(position.speed))
    carte.nommerRue(carContext.virage.rueVisible())
    cadran.montrer(position, carContext.virage.vitesse.value)
    cadran.isVisible = carContext.virage.cadranVisible()
    carte.signaler(carContext.virage.bulletin.value?.alertes.orEmpty())
    if (!localise) {
      localise = true
      invalidate()
    }
  }

  fun annoncer(guidage: Guidage?) {
    val navigation = carContext.getCarService(NavigationManager::class.java)
    if ((guidage != null) != navigue) {
      navigue = guidage != null
      if (navigue) navigation.navigationStarted() else navigation.navigationEnded()
    }
    if (guidage != null) navigation.updateTrip(voyage(guidage))
    invalidate()
  }

  fun alerter(proche: Proche?) {
    cadran.limiter(carContext.virage.vitesse.value)
    cadran.isVisible = localise && carContext.virage.cadranVisible()
    etiquette.isVisible = proche != null && proche.signalee && !proche.zone
    bandeau.alleger(etiquette.isVisible)
    if (proche == null || !etiquette.isVisible) return
    val maintenant = SystemClock.elapsedRealtime()
    val nature = nature(proche.alerte.genre)
    etiquette.backgroundTintList = carContext.getColorStateList(nature.fond)
    etiquette.setTextColor(carContext.getColor(nature.encre))
    etiquette.compoundDrawableTintList = carContext.getColorStateList(nature.encre)
    val cote = (SIGNE_DP * carContext.resources.displayMetrics.density).roundToInt()
    etiquette.setCompoundDrawables(carContext.getDrawable(nature.icone)?.apply { setBounds(0, 0, cote, cote) }, null, null, null)
    val textes = listOf(proche.alerte.titre, carContext.texteProche(proche)).filter(String::isNotEmpty)
    val ligne = textes.joinToString("\u2002")
    val place = etiquette.maxWidth - etiquette.compoundPaddingLeft - etiquette.compoundPaddingRight
    etiquette.text = if (etiquette.paint.measureText(ligne) <= place) ligne else textes.joinToString("\n")
    if (carContext.virage.proposition.value != null) return
    signalees.values.removeAll { maintenant - it > SIGNAL_OUBLI_MS }
    val nouvelle = signalees.put(proche.alerte.id, maintenant) == null
    if (nouvelle && carContext.carAppApiLevel >= CarAppApiLevels.LEVEL_5) {
      finSignal = maintenant + SIGNAL_MS
      signaler(proche, nature)
    }
    etiquette.isVisible = maintenant >= finSignal
  }

  private fun signaler(proche: Proche, nature: Nature) {
    val fin = finSignal
    fun rendre() {
      if (finSignal != fin) return
      finSignal = 0
      alerter(carContext.virage.proche.value)
    }
    carContext.getCarService(AppManager::class.java).showAlert(
      Alert.Builder(proche.alerte.id.hashCode(), CarText.create(proche.alerte.titre), SIGNAL_MS)
        .setSubtitle(CarText.create(carContext.texteProche(proche)))
        .setIcon(CarIcon.Builder(IconCompat.createWithBitmap(carContext.pastille(nature))).build())
        .setCallback(
          object : AlertCallback {
            override fun onCancel(raison: Int) = rendre()

            override fun onDismiss() = rendre()
          },
        )
        .build(),
    )
  }

  fun proposer(offre: Proposition) {
    val arrivee = carContext.arriveeOffre(offre)
    val texte = carContext.texteOffre(offre)
    if (carContext.carAppApiLevel < CarAppApiLevels.LEVEL_5) {
      CarToast.makeText(carContext, listOf(carContext.getString(R.string.autre_trajet), arrivee, texte).joinToString(", "), CarToast.LENGTH_LONG).show()
      return
    }
    val prendre = Action.Builder().setTitle(carContext.getString(R.string.prendre)).setFlags(Action.FLAG_PRIMARY)
      .setOnClickListener { carContext.virage.accepterDetour() }.build()
    val ignorer = Action.Builder().setTitle(carContext.getString(R.string.ignorer))
      .setOnClickListener { carContext.virage.proposition.value = null }.build()
    carContext.getCarService(AppManager::class.java).showAlert(
      Alert.Builder(OFFRE, CarText.create(arrivee), OFFRE_MS)
        .setSubtitle(CarText.create(texte))
        .setIcon(icone(R.drawable.ic_trajet))
        .addAction(prendre)
        .addAction(ignorer)
        .build(),
    )
  }

  fun offrirReprise(route: EnRoute?) {
    if (route == null) {
      if (offerte != null) carContext.getCarService(AppManager::class.java).dismissAlert(REPRISE)
      offerte = null
      return
    }
    if (route == offerte || ServiceTrajet.refus.value || carContext.carAppApiLevel < CarAppApiLevels.LEVEL_5) return
    offerte = route
    val virage = carContext.virage
    val reprendre = Action.Builder().setTitle(carContext.getString(R.string.reprendre)).setFlags(Action.FLAG_PRIMARY).setOnClickListener {
      lifecycleScope.launch {
        val raison = virage.reprendre(route).raison
        if (raison != null) CarToast.makeText(carContext, raison, CarToast.LENGTH_LONG).show()
      }
    }.build()
    val ignorer = Action.Builder().setTitle(carContext.getString(R.string.ignorer)).setOnClickListener { virage.carnet.finir() }.build()
    carContext.getCarService(AppManager::class.java).showAlert(
      Alert.Builder(REPRISE, CarText.create(carContext.getString(R.string.reprendre_trajet)), OFFRE_MS)
        .setSubtitle(CarText.create(route.arrivee.nom))
        .setIcon(icone(R.drawable.ic_trajet))
        .addAction(reprendre)
        .addAction(ignorer)
        .build(),
    )
  }

  private fun voyage(guidage: Guidage): Trip {
    val nom = carContext.virage.enRoute.value?.arrivee?.nom ?: carContext.getString(R.string.nom)
    val trajet = Trip.Builder().addDestination(Destination.Builder().setName(nom).build(), estimation(guidage))
    if (guidage.horsRoute) return trajet.setLoading(true).build()
    val etape = TravelEstimate.Builder(distance(guidage.distanceM), heure(guidage)).build()
    return trajet.addStep(pas(guidage.prochaine, guidage.voies), etape).build()
  }

  private fun estimation(guidage: Guidage) =
    TravelEstimate.Builder(distance(guidage.resteM), heure(guidage)).setRemainingTimeSeconds(guidage.resteS.toLong()).build()

  private fun heure(guidage: Guidage) = DateTimeWithZone.create(guidage.heure, TimeZone.getDefault())

  private fun distance(metres: Int) =
    if (metres < 1000) Distance.create(metres.toDouble(), Distance.UNIT_METERS)
    else Distance.create(metres / 1000.0, if (metres < 10_000) Distance.UNIT_KILOMETERS_P1 else Distance.UNIT_KILOMETERS)

  private fun pas(manoeuvre: Manoeuvre, voies: List<Voie> = emptyList()): Step {
    val texte = CarText.Builder(carContext.texteManoeuvre(manoeuvre))
    if (manoeuvre.nom.isNotEmpty()) carContext.texteSortie(manoeuvre)?.let(texte::addVariant)
    val signe = manoeuvre.angle?.let {
      Maneuver.Builder(Maneuver.TYPE_ROUNDABOUT_ENTER_AND_EXIT_CCW_WITH_ANGLE).setRoundaboutExitNumber(manoeuvre.sortie).setRoundaboutExitAngle(it)
    } ?: Maneuver.Builder(signe(manoeuvre.type).voiture)
    return Step.Builder(texte.build())
      .setManeuver(signe.setIcon(CarIcon.Builder(carContext.image(manoeuvre)).build()).build())
      .apply {
        voies.forEach { addLane(voie(it)) }
        if (voies.isNotEmpty()) setLanesImage(CarIcon.Builder(IconCompat.createWithBitmap(carContext.dessinerVoies(voies))).build())
      }
      .build()
  }

  private fun consigne(guidage: Guidage): NavigationInfo = when {
    guidage.arrive -> MessageInfo.Builder(carContext.getString(R.string.arrive)).setText(carContext.texteConsigne(guidage)).build()
    carContext.virage.gpsPerdu.value -> estimee(guidage)
    guidage.horsRoute -> RoutingInfo.Builder().setLoading(true).build()
    else -> RoutingInfo.Builder()
      .setCurrentStep(pas(guidage.prochaine, guidage.voies), distance(guidage.distanceM))
      .apply { guidage.suivante?.let { setNextStep(pas(it)) } }
      .build()
  }

  private fun estimee(guidage: Guidage): MessageInfo {
    if (guidage.horsRoute) return MessageInfo.Builder(carContext.getString(R.string.gps_perdu)).setText(carContext.getString(R.string.hors_route)).build()
    val suite = listOf(carContext.getString(R.string.dans_environ, texteDistance(guidage.distanceM)), carContext.texteManoeuvre(guidage.prochaine))
    return MessageInfo.Builder(carContext.getString(R.string.gps_estime))
      .setText(suite.filter(String::isNotEmpty).joinToString(", "))
      .setImage(CarIcon.Builder(carContext.image(guidage.prochaine)).build())
      .build()
  }

  fun changerTheme() {
    carte.appliquerStyle(carContext.isDarkMode)
  }

  override fun onSurfaceAvailable(conteneur: SurfaceContainer) {
    detacher()
    val surface = conteneur.surface ?: return
    largeur = conteneur.width
    hauteur = conteneur.height
    val ecran = carContext.getSystemService(DisplayManager::class.java).createVirtualDisplay(
      "virage", largeur, hauteur, conteneur.dpi, surface, DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY,
    )
    affichage = ecran
    fenetre = Presentation(carContext, ecran.display).apply {
      setContentView(carte.vue)
      show()
    }
  }

  override fun onSurfaceDestroyed(conteneur: SurfaceContainer) = detacher()

  private fun detacher() {
    fenetre?.dismiss()
    fenetre = null
    (carte.vue.parent as? ViewGroup)?.removeView(carte.vue)
    affichage?.release()
    affichage = null
  }

  override fun onDestroy(owner: LifecycleOwner) {
    if (navigue) carContext.getCarService(NavigationManager::class.java).navigationEnded()
    navigue = false
    carContext.virage.enVoiture = false
    detacher()
  }

  override fun onStableAreaChanged(libre: Rect) {
    if (libre.isEmpty) return
    carte.marges(libre, largeur, hauteur)
    bandeau.placer(libre, hauteur)
    etiquette.maxWidth = (libre.width() - 2 * MARGE_DP * carContext.resources.displayMetrics.density).roundToInt()
    if (coin.translationX == 0f) collerADroite(libre)
    coin.translationY = libre.bottom - hauteur - 2 * MARGE_DP * carContext.resources.displayMetrics.density
    carte.vue.post { if (apercu != null) carte.cadrer() }
  }

  override fun onVisibleAreaChanged(visible: Rect) {
    if (!visible.isEmpty) collerADroite(visible)
  }

  private fun collerADroite(zone: Rect) {
    coin.translationX = zone.right - largeur - MARGE_DP * carContext.resources.displayMetrics.density
  }

  override fun onScroll(x: Float, y: Float) = carte.glisser(x, y)

  override fun onClick(x: Float, y: Float) {
    val virage = carContext.virage
    if (virage.enRoute.value != null || carContext.carAppApiLevel < CarAppApiLevels.LEVEL_5) return
    if (!localise || !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED) || !deplacee && carte.suit()) return
    val touche = carte.lieuEn(x, y) ?: return
    val point = virage.pointSurLaCarte(touche.latitude, touche.longitude)
    viser(point)
    visee?.cancel()
    visee = lifecycleScope.launch { confirmer(virage.nommer(point)) }
  }

  fun confirmer(lieu: Lieu) {
    viser(lieu)
    val aller = Action.Builder().setTitle(carContext.getString(R.string.partir)).setFlags(Action.FLAG_PRIMARY)
      .setOnClickListener { screenManager.push(EcranTrajets(carContext, lieu)) }.build()
    val ignorer = Action.Builder().setTitle(carContext.getString(R.string.ignorer)).setOnClickListener { viser(null) }.build()
    carContext.getCarService(AppManager::class.java).showAlert(
      Alert.Builder(VISEE, CarText.create(carContext.getString(R.string.aller_ici)), OFFRE_MS)
        .setSubtitle(CarText.create(lieu.nom))
        .setIcon(icone(R.drawable.ic_lieu))
        .addAction(aller)
        .addAction(ignorer)
        .setCallback(
          object : AlertCallback {
            override fun onCancel(raison: Int) {
              if (raison == AlertCallback.REASON_USER_ACTION && vise == lieu) viser(null)
            }

            override fun onDismiss() = Unit
          },
        )
        .build(),
    )
  }

  override fun onScale(x: Float, y: Float, facteur: Float) = carte.zoomer(Math.log(facteur.toDouble()) / Math.log(2.0))

  override fun onGetTemplate(): Template {
    if (!carContext.virage.accessible()) return demanderConnexion()
    if (!carContext.positionAutorisee()) return demanderPosition()
    val guidage = carContext.virage.guidage.value
    val modele = NavigationTemplate.Builder()
      .setBackgroundColor(CarColor.PRIMARY)
      .setActionStrip(actions(guidage))
      .setPanModeListener { deplacee = it }
      .setMapActionStrip(
        ActionStrip.Builder()
          .addAction(Action.PAN)
          .addAction(action(R.drawable.ic_plus) { carte.zoomer(1.0) })
          .addAction(action(R.drawable.ic_moins) { carte.zoomer(-1.0) })
          .addAction(action(R.drawable.ic_recentrer, ::recentrer))
          .build(),
      )
    if (!localise) {
      modele.setNavigationInfo(
        MessageInfo.Builder(carContext.getString(R.string.position_attendue))
          .setText(carContext.getString(R.string.position_attendue_detail))
          .build(),
      )
    }
    if (guidage == null && ServiceTrajet.refus.value) {
      modele.setNavigationInfo(
        MessageInfo.Builder(carContext.getString(R.string.suivi_refuse)).setText(carContext.getString(R.string.suivi_refuse_detail)).build(),
      )
    }
    if (guidage != null) {
      modele.setNavigationInfo(consigne(guidage))
      if (!guidage.arrive) modele.setDestinationTravelEstimate(estimation(guidage))
    }
    return modele.build()
  }

  private fun recentrer() {
    visee?.cancel()
    viser(null)
    carte.recentrer()
  }

  private fun actions(guidage: Guidage?): ActionStrip {
    val aller = Action.Builder().setTitle(carContext.getString(R.string.aller)).setIcon(icone(R.drawable.ic_aller))
      .setOnClickListener { screenManager.push(EcranDestinations(carContext, vise)) }.build()
    if (guidage == null) return ActionStrip.Builder().addAction(aller).build()
    val voix = carContext.virage.voix
    return ActionStrip.Builder()
      .addAction(aller)
      .addAction(action(if (voix.muette.value) R.drawable.ic_muet else R.drawable.ic_son, voix::basculer))
      .addAction(action(R.drawable.ic_carburant) { screenManager.push(EcranStations(carContext)) })
      .addAction(action(R.drawable.ic_effacer) { carContext.virage.arreterLeTrajet() })
      .build()
  }

  private fun demanderConnexion(): Template = MessageTemplate.Builder(carContext.getString(R.string.connexion_voiture))
    .setTitle(carContext.getString(R.string.nom))
    .setHeaderAction(Action.APP_ICON)
    .build()

  private fun demanderPosition(): Template {
    val autoriser = Action.Builder()
      .setTitle(carContext.getString(R.string.autoriser))
      .setOnClickListener(
        ParkedOnlyOnClickListener.create {
          carContext.requestPermissions(
            listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION),
          ) { _, _ ->
            suivre()
            invalidate()
          }
        },
      )
      .build()
    return MessageTemplate.Builder(carContext.getString(R.string.position_refusee))
      .setTitle(carContext.getString(R.string.nom))
      .setHeaderAction(Action.APP_ICON)
      .addAction(autoriser)
      .build()
  }

  private fun action(icone: Int, faire: () -> Unit) = Action.Builder()
    .setIcon(icone(icone))
    .setOnClickListener(faire)
    .build()

  private fun icone(icone: Int) = CarIcon.Builder(IconCompat.createWithResource(carContext, icone)).build()
}
