package fr.plbls.virage

import android.Manifest
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Rect
import android.location.Location
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.method.LinkMovementMethod
import android.transition.AutoTransition
import android.transition.TransitionManager
import android.transition.TransitionSet
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityManager.FLAG_CONTENT_CONTROLS
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.activity.viewModels
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.core.view.children
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

private const val REPLI_MS = 10_000
private const val OUVERTURE_MS = 200L
private const val DOUBLE_APPUI_MS = 800L

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false
  private var reprise: EnRoute? = null
  private var bords = Insets.NONE
  private var deplie = false
  private val replier = Runnable { deplier(false) }

  private val demande = registerForActivityResult(RequestMultiplePermissions()) {}
  private val parametres = registerForActivityResult(StartActivityForResult()) { retour ->
    retour.data?.getStringExtra(AJOUTER)?.let { definir(Repere.valueOf(it)) }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    window.isNavigationBarContrastEnforced = false
    val nuit = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    carte = Carte(this, lifecycle, nuit)
    setContentView(R.layout.telephone)
    findViewById<FrameLayout>(R.id.racine).addView(carte.vue, 0)
    poserLesMarges()
    ecouterLesBoutons()
    ecouterLaRecherche()
    afficherAcces(virage.accessible())
    if (savedInstanceState == null) {
      demande.launch(
        listOfNotNull(
          Manifest.permission.ACCESS_FINE_LOCATION,
          Manifest.permission.ACCESS_COARSE_LOCATION,
          Manifest.permission.POST_NOTIFICATIONS.takeIf { Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU },
        ).toTypedArray(),
      )
      intent?.data?.let(depart::connecter)
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.RESUMED) {
        autorisee = positionAutorisee()
        launch { virage.acces.collect(::afficherAcces) }
        launch { tenter { virage.session.jeton() } }
        launch {
          combine(depart.etat, ServiceTrajet.enCours, virage.enRoute, ::Triple).collect { (etat, actif, enRoute) ->
            afficher(etat, actif, enRoute)
            afficherGuidage(virage.guidage.value)
          }
        }
        launch { virage.guidage.collect(::afficherGuidage) }
        launch { virage.gpsPerdu.collect { afficherGuidage(virage.guidage.value) } }
        launch { carte.ecartee.collect { afficherRecentrer() } }
        launch {
          virage.aReprendre().collect {
            reprise = it
            afficherReprise()
          }
        }
        launch { virage.vitesse.collect(::afficherLimite) }
        launch { virage.proche.collect { afficherAlerte() } }
        launch { virage.proposition.collect { afficherOffre() } }
        launch { virage.bulletin.collect { afficherAlertes() } }
        launch { virage.voix.muette.collect(::afficherSon) }
        launch { virage.voix.absente.collect { if (it) Toast.makeText(this@EcranTelephone, R.string.voix_absente, Toast.LENGTH_LONG).show() } }
        if (autorisee) {
          virage.positions.collect {
            carte.placer(virage.surLaRoute(it))
            carte.parcourir(virage.suivie, virage.parcouru)
            carte.montrerLaSuite(virage.suiteDuTrajet(it.speed))
            carte.nommerRue(virage.rueVisible())
            afficherVitesse(it)
            afficherAlertes()
          }
        }
      }
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    intent.data?.let(depart::connecter)
  }

  private fun poserLesMarges() {
    val racine = findViewById<FrameLayout>(R.id.racine)
    val bas = findViewById<View>(R.id.bas)
    val panneau = findViewById<View>(R.id.panneau)
    val ouvert = findViewById<View>(R.id.ouvert)
    val arrivee = findViewById<View>(R.id.arrivee)
    val voile = findViewById<View>(R.id.voile)
    val resultats = findViewById<View>(R.id.resultats)
    val acces = findViewById<View>(R.id.acces)
    val hauteurBarre = resources.getDimensionPixelSize(R.dimen.hauteur_barre)
    val basPanneau = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    val tete = findViewById<View>(R.id.tete)
    val consigne = findViewById<View>(R.id.consigne).apply { clipToOutline = true }
    val flottants = listOf(R.id.tete, R.id.retour).map { findViewById<View>(it) }
    val colonne = if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) mettreEnColonne(racine, tete, listOf(panneau, ouvert, arrivee)) else null
    var haut = 0
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val clavier = marges.getInsets(WindowInsetsCompat.Type.ime())
      bords = barres
      acces.updatePadding(top = barres.top, bottom = barres.bottom)
      voile.updateLayoutParams { height = barres.top + basPanneau }
      if (colonne != null) {
        val cote = barres.left + resources.getDimensionPixelSize(R.dimen.colonne)
        colonne.updateLayoutParams { width = cote }
        colonne.updatePadding(left = barres.left, top = barres.top)
        panneau.updatePadding(bottom = basPanneau + barres.bottom)
        listOf(ouvert, arrivee).forEach { it.translationY = -barres.bottom.toFloat() }
        listOf(bas, resultats).forEach { vue -> vue.updateLayoutParams<ViewGroup.MarginLayoutParams> { marginStart = cote } }
        findViewById<View>(R.id.retour).run {
          translationX = cote.toFloat()
          translationY = barres.top.toFloat()
        }
        bas.updatePadding(right = barres.right, bottom = barres.bottom)
        resultats.updatePadding(top = barres.top, right = barres.right + basPanneau, bottom = maxOf(barres.bottom, clavier.bottom))
        return@setOnApplyWindowInsetsListener marges
      }
      haut = barres.top + hauteurBarre
      flottants.forEach { it.translationY = barres.top.toFloat() }
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      poserLeBas()
      resultats.updatePadding(top = haut, bottom = maxOf(barres.bottom, clavier.bottom))
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val plancher = listOf(panneau, ouvert).firstOrNull { it.isVisible }?.hautDans(racine) ?: (arrivee.hautDans(racine) - basPanneau)
      val zone = if (colonne == null) Rect(0, if (consigne.isVisible) tete.y.toInt() + consigne.bottom else haut, racine.width, plancher)
      else Rect(colonne.width, bords.top, racine.width - bords.right, racine.height - bords.bottom)
      carte.marges(zone, racine.width, racine.height)
    }
  }

  private fun View.hautDans(racine: ViewGroup) = Rect().also { racine.offsetDescendantRectToMyCoords(this, it) }.top

  private fun poserLeBas() {
    val bas = findViewById<View>(R.id.bas)
    val panneau = findViewById<View>(R.id.panneau)
    if (panneau.parent === bas) bas.updatePadding(bottom = if (panneau.isVisible) 0 else bords.bottom)
  }

  private fun mettreEnColonne(racine: FrameLayout, tete: View, panneaux: List<View>) = LinearLayout(this).also { colonne ->
    (panneaux + tete).forEach { (it.parent as ViewGroup).removeView(it) }
    val marge = resources.getDimensionPixelSize(R.dimen.marge_barre)
    val defile = ScrollView(this).apply {
      isVerticalScrollBarEnabled = false
      isFillViewport = true
      addView(FrameLayout(context).apply { 
        panneaux.forEach { addView(it, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM).apply { if (it.id != R.id.panneau) setMargins(marge, marge, marge, marge) }) }
       })
    }
    tete.updatePadding(bottom = resources.getDimensionPixelSize(R.dimen.marge_panneau) / 2)
    colonne.orientation = LinearLayout.VERTICAL
    colonne.addView(tete)
    colonne.addView(defile, LinearLayout.LayoutParams(-1, 0, 1f))
    racine.addView(colonne, racine.indexOfChild(findViewById(R.id.resultats)) + 1, FrameLayout.LayoutParams(-2, -1))
  }

  private fun ecouterLesBoutons() {
    findViewById<View>(R.id.recentrer).setOnClickListener { carte.recentrer() }
    findViewById<View>(R.id.sources).setOnClickListener { montrerSources() }
    findViewById<View>(R.id.son).setOnClickListener { virage.voix.basculer() }
    findViewById<View>(R.id.refus).setOnClickListener {
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }
    findViewById<View>(R.id.retour).setOnClickListener { quitter() }
    mapOf(R.id.carburant to Genre.CARBURANT, R.id.parking to Genre.PARKING, R.id.recharge to Genre.RECHARGE).forEach { (puce, genre) ->
      findViewById<View>(puce).setOnClickListener { depart.montrer(genre) }
    }
    mapOf(R.id.maison to Repere.MAISON, R.id.travail to Repere.TRAVAIL, R.id.favoris to Repere.FAVORI).forEach { (puce, repere) ->
      findViewById<View>(puce).run {
        setOnClickListener {
          val lieux = virage.carnet.lieux(repere)
          when {
            lieux.isEmpty() -> definir(repere)
            lieux.size == 1 && repere != Repere.FAVORI -> depart.aller(lieux.first())
            else -> depart.lister(repere)
          }
        }
        setOnLongClickListener {
          ouvrirParametres()
          true
        }
      }
    }
    findViewById<View>(R.id.parametres).setOnClickListener { ouvrirParametres() }
    findViewById<View>(R.id.favori).setOnClickListener {
      val arrivee = (depart.etat.value as? Etat.Choix)?.arrivee ?: return@setOnClickListener
      virage.carnet.run { if (favori(arrivee)) retirer(Repere.FAVORI, arrivee) else garder(Repere.FAVORI, arrivee) }
      afficherFavori(arrivee)
    }
    listOf(Triple(R.id.arrivee, R.string.voir_trajet, true), Triple(R.id.replier, R.string.replier_trajet, false)).forEach { (vue, action, oui) ->
      findViewById<View>(vue).run {
        setOnClickListener { deplier(oui) }
        ViewCompat.replaceAccessibilityAction(this, AccessibilityActionCompat.ACTION_CLICK, getString(action), null)
      }
    }
    findViewById<View>(R.id.arreter).setOnClickListener { virage.arreterLeTrajet() }
    findViewById<View>(R.id.chercher).setOnClickListener {
      deplier(false)
      findViewById<View>(R.id.barre).isVisible = true
      ouvrirClavier()
    }
    findViewById<View>(R.id.reprendre).setOnClickListener { reprise?.let(depart::reprendre) }
    findViewById<View>(R.id.etape).setOnClickListener { retirerEtape() }
    findViewById<View>(R.id.stations).setOnClickListener {
      deplier(false)
      depart.montrer(Genre.CARBURANT, surTrajet = true)
    }
    findViewById<View>(R.id.oublier).setOnClickListener { depart.oublier() }
    findViewById<View>(R.id.prendre).setOnClickListener { virage.accepterDetour() }
    findViewById<View>(R.id.ignorer).setOnClickListener { virage.proposition.value = null }
    listOf(R.id.connexion, R.id.entrer).forEach { bouton -> findViewById<View>(bouton).setOnClickListener { connecter() } }
    findViewById<View>(R.id.quitter).setOnClickListener { quitter() }
    findViewById<View>(R.id.trajet).setOnClickListener {
      val choix = depart.etat.value as? Etat.Choix
      when {
        choix == null -> if (ServiceTrajet.enCours.value) virage.arreterLeTrajet() else ServiceTrajet.demarrer(this)
        choix.connexion -> connecter()
        choix.trajets.isEmpty() -> depart.aller(choix.arrivee)
        else -> partir(choix)
      }
    }
    carte.auAppuiLong {
      val etat = depart.etat.value
      if (virage.guidage.value == null && (etat == Etat.Accueil || etat is Etat.Choix)) depart.viser(it.latitude, it.longitude)
    }
    retourSysteme = onBackPressedDispatcher.addCallback(this, false) { if (deplie) deplier(false) else quitter() }
  }

  private fun ouvrirParametres() = parametres.launch(Intent(this, EcranParametres::class.java))

  private fun definir(repere: Repere) {
    depart.definir(repere)
    ouvrirClavier()
  }

  private fun ouvrirClavier() {
    findViewById<EditText>(R.id.recherche).requestFocus()
    clavier().show(WindowInsetsCompat.Type.ime())
  }

  private fun retirerEtape() {
    val bouton = findViewById<View>(R.id.etape)
    bouton.isEnabled = false
    lifecycleScope.launch {
      val raison = virage.passerPar(null)
      bouton.isEnabled = true
      if (raison != null) Toast.makeText(this@EcranTelephone, raison, Toast.LENGTH_LONG).show()
    }
  }

  private fun ecouterLaRecherche() {
    val champ = findViewById<EditText>(R.id.recherche)
    champ.setOnFocusChangeListener { _, actif -> if (actif) depart.chercher(champ.text.toString(), carte.derniere) }
    champ.doAfterTextChanged { if (champ.hasFocus()) depart.chercher(it.toString(), carte.derniere) }
    champ.setOnEditorActionListener { _, _, _ ->
      clavier().hide(WindowInsetsCompat.Type.ime())
      true
    }
    findViewById<View>(R.id.effacer).setOnClickListener { champ.text.clear() }
  }

  private fun clavier() = WindowCompat.getInsetsController(window, window.decorView)

  private fun quitter() {
    depart.accueil()
    carte.recentrer()
  }

  private fun connecter() {
    try {
      startActivity(Intent(Intent.ACTION_VIEW, virage.session.adresseConnexion()))
    } catch (_: ActivityNotFoundException) {
      Toast.makeText(this, R.string.sans_navigateur, Toast.LENGTH_LONG).show()
    }
  }

  private fun partir(choix: Etat.Choix) {
    virage.partir(virage.vers(choix.arrivee, choix.trajets[choix.choisi]))
    depart.accueil()
    carte.recentrer()
  }

  private fun afficherAcces(ouvert: Boolean) {
    val acces = findViewById<View>(R.id.acces)
    acces.isVisible = !ouvert
    findViewById<ViewGroup>(R.id.racine).children.filter { it != acces }.forEach {
      it.importantForAccessibility = if (ouvert) View.IMPORTANT_FOR_ACCESSIBILITY_AUTO else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
    }
    if (!ouvert) clavier().hide(WindowInsetsCompat.Type.ime())
  }

  private fun afficher(etat: Etat, actif: Boolean, enRoute: EnRoute?) {
    val proches = etat as? Etat.Proches
    val recherche = etat is Etat.Recherche || proches != null
    val choix = etat as? Etat.Choix
    retourSysteme.isEnabled = etat != Etat.Accueil || deplie
    listOf(R.id.resultats, R.id.quitter).forEach { findViewById<View>(it).isVisible = recherche }
    listOf(R.id.marque, R.id.parametres).forEach { findViewById<View>(it).isVisible = !recherche }
    findViewById<View>(R.id.favori).isVisible = choix != null
    findViewById<View>(R.id.barre).isVisible = choix == null
    findViewById<View>(R.id.retour).isVisible = choix != null
    afficherRecentrer()
    findViewById<EditText>(R.id.recherche).let { champ ->
      findViewById<View>(R.id.effacer).isVisible = recherche && champ.text.isNotEmpty()
      if (!recherche && (champ.hasFocus() || champ.text.isNotEmpty())) {
        champ.clearFocus()
        champ.text.clear()
        clavier().hide(WindowInsetsCompat.Type.ime())
      }
    }
    findViewById<View>(R.id.puces).isVisible = etat == Etat.Accueil && virage.guidage.value == null
    if (etat is Etat.Recherche) afficherLieux(etat.lieux, etat.message)
    if (proches != null) afficherLieux(proches.lieux, proches.message)
    afficherFiltre(etat)
    if (choix != null) afficherChoix(choix) else afficherAccueil(actif, enRoute)
    afficherReprise()
  }

  private fun afficherRecentrer() {
    findViewById<View>(R.id.recentrer).isVisible = carte.ecartee.value && (depart.etat.value as? Etat.Choix)?.trajets.isNullOrEmpty()
  }

  private fun afficherReprise() = findViewById<Button>(R.id.reprendre).run {
    val route = reprise
    isVisible = route != null && autorisee && depart.etat.value == Etat.Accueil
    if (route != null) text = getString(R.string.reprendre_vers, route.arrivee.nom)
  }

  private fun afficherGuidage(guidage: Guidage?) {
    val visible = guidage != null && depart.etat.value == Etat.Accueil
    if (!visible) deplier(false)
    listOf(R.id.son, R.id.manoeuvre, R.id.voies).forEach { findViewById<View>(it).isVisible = visible }
    findViewById<View>(R.id.panneau).isVisible = !visible
    findViewById<View>(R.id.arrivee).isVisible = visible && !deplie
    findViewById<View>(R.id.ouvert).isVisible = visible && deplie
    poserLeBas()
    findViewById<Cadran>(R.id.cadran).direGpsPerdu = !visible
    afficherCadran()
    findViewById<View>(R.id.puces).isVisible = !visible && depart.etat.value == Etat.Accueil
    afficherAlerte()
    afficherOffre()
    findViewById<View>(R.id.barre).isVisible = !visible && depart.etat.value !is Etat.Choix
    if (guidage != null && !virage.enVoiture) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    if (guidage == null || !visible) return
    findViewById<ImageView>(R.id.signe).run {
      val angle = guidage.versLaRoute
      rotation = if (guidage.horsRoute && angle != null) angle.toFloat() else 0f
      when {
        !guidage.horsRoute -> setImageIcon(image(guidage.prochaine).toIcon(context))
        angle == null -> setImageResource(R.drawable.ic_trajet)
        else -> setImageResource(R.drawable.ic_tout_droit)
      }
    }
    findViewById<TextView>(R.id.dans).run {
      text = titreConsigne(guidage)
      setTextColor(getColor(if (virage.gpsPerdu.value) R.color.gris else R.color.encre))
    }
    findViewById<TextView>(R.id.rue).text = texteConsigne(guidage)
    findViewById<ImageView>(R.id.voies).run {
      val voies = guidage.voies
      isVisible = voies.isNotEmpty()
      setImageBitmap(if (voies.isEmpty()) null else dessinerVoies(voies))
      contentDescription = if (voies.isEmpty()) null else texteVoies(voies)
    }
    guidage.suivante?.let {
      findViewById<ImageView>(R.id.signe_ensuite).setImageIcon(image(it).toIcon(this))
      findViewById<TextView>(R.id.rue_ensuite).text = texteManoeuvre(it)
    }
    afficherArrivee(guidage)
  }

  private fun afficherArrivee(guidage: Guidage) {
    listOf(R.id.heure, R.id.heure_ouverte).forEach { findViewById<TextView>(it).text = texteHeure(guidage.heure) }
    listOf(R.id.reste, R.id.reste_ouvert).forEach { findViewById<TextView>(it).text = texteReste(guidage) }
    findViewById<TextView>(R.id.retard).run {
      val retard = virage.circulation.retardS.value
      isVisible = retard >= 60
      text = getString(R.string.retard_trafic, texteDuree(retard))
    }
    val etape = virage.etapeRestante
    findViewById<View>(R.id.ligne_etape).isVisible = etape != null
    findViewById<TextView>(R.id.heure_etape).run {
      isVisible = guidage.etape != null
      guidage.etape?.let { text = getString(R.string.etape_a, texteHeure(it.heure)) }
    }
    findViewById<TextView>(R.id.nom_etape).text = etape?.nom
  }

  private fun deplier(oui: Boolean) {
    if (oui == deplie) return
    deplie = oui
    val ouvert = findViewById<View>(R.id.ouvert)
    TransitionManager.beginDelayedTransition(ouvert.parent as ViewGroup, AutoTransition().setOrdering(TransitionSet.ORDERING_TOGETHER).setDuration(OUVERTURE_MS))
    ouvert.removeCallbacks(replier)
    findViewById<View>(R.id.arreter).run {
      isEnabled = false
      postDelayed({ isEnabled = true }, DOUBLE_APPUI_MS)
    }
    if (oui) ouvert.postDelayed(replier, getSystemService(AccessibilityManager::class.java).getRecommendedTimeoutMillis(REPLI_MS, FLAG_CONTENT_CONTROLS).toLong())
    retourSysteme.isEnabled = oui || depart.etat.value != Etat.Accueil
    val visible = virage.guidage.value != null && depart.etat.value == Etat.Accueil
    findViewById<View>(R.id.arrivee).isVisible = visible && !oui
    ouvert.isVisible = visible && oui
  }

  private fun afficherBande() {
    val accueil = depart.etat.value == Etat.Accueil
    val guidage = virage.guidage.value
    val bande = when {
      virage.proche.value?.zone == false -> R.id.alerte
      guidage != null && virage.gpsPerdu.value -> R.id.perdu
      virage.proposition.value != null -> R.id.offre
      guidage?.suit == true && guidage.suivante != null -> R.id.ensuite
      else -> null
    }
    listOf(R.id.alerte, R.id.perdu, R.id.offre, R.id.ensuite).forEach { findViewById<View>(it).isVisible = it == bande }
    findViewById<View>(R.id.consigne).isVisible = accueil && (guidage != null || bande != null)
  }

  private fun afficherAlerte() {
    val proche = virage.proche.value
    afficherBande()
    afficherLimite(virage.vitesse.value)
    afficherCadran()
    if (proche == null || proche.zone) return
    val nature = nature(proche.alerte.genre)
    findViewById<View>(R.id.alerte).backgroundTintList = getColorStateList(nature.fond)
    findViewById<ImageView>(R.id.alerte_signe).run {
      setImageResource(nature.icone)
      imageTintList = getColorStateList(nature.encre)
    }
    listOf(R.id.alerte_titre to proche.alerte.titre, R.id.alerte_distance to texteProche(proche)).forEach { (vue, texte) ->
      findViewById<TextView>(vue).run {
        text = texte
        setTextColor(getColor(nature.encre))
      }
    }
  }

  private fun afficherOffre() {
    afficherBande()
    virage.proposition.value?.let { findViewById<TextView>(R.id.offre_gain).text = virage.texteOffre(it) }
  }

  private fun afficherLimite(etat: Vitesse?) = findViewById<Cadran>(R.id.cadran).limiter(etat)

  private fun afficherAlertes() {
    carte.signaler(virage.bulletin.value?.alertes.orEmpty(), virage.reserveAlertes())
  }

  private fun afficherFiltre(etat: Etat) {
    val proches = etat as? Etat.Proches
    val recherche = etat as? Etat.Recherche
    val derniers = recherche?.derniers == true && recherche.lieux.isNotEmpty()
    findViewById<View>(R.id.connexion).isVisible = proches?.connexion == true
    findViewById<TextView>(R.id.titre_proches).apply {
      val titre = when {
        proches != null -> if (proches.surTrajet) R.string.stations_trajet else proches.genre.titre
        recherche?.pour != null -> recherche.pour.demande
        recherche?.liste != null -> recherche.liste.liste
        else -> R.string.derniers.takeIf { derniers }
      }
      isVisible = titre != null
      titre?.let(::setText)
    }
    findViewById<View>(R.id.oublier).isVisible = derniers && recherche.pour == null
    findViewById<View>(R.id.filtre).isVisible = proches?.genre == Genre.CARBURANT
    if (proches?.genre != Genre.CARBURANT) return
    findViewById<LinearLayout>(R.id.essences).puces(Essence.entries, proches.essence, Essence::nom) { depart.montrer(Genre.CARBURANT, it, proches.surTrajet) }
  }

  private fun afficherSon(muette: Boolean) = findViewById<ImageButton>(R.id.son).run {
    setImageResource(if (muette) R.drawable.ic_muet else R.drawable.ic_son)
    contentDescription = getString(if (muette) R.string.remettre_voix else R.string.couper_voix)
  }

  private fun afficherVitesse(position: Location) {
    findViewById<Cadran>(R.id.cadran).montrer(position, virage.vitesse.value)
    afficherCadran()
  }

  private fun afficherCadran() {
    val visible = depart.etat.value == Etat.Accueil && carte.derniere != null && virage.cadranVisible()
    findViewById<View>(R.id.cadran).isVisible = visible
    findViewById<View>(R.id.cote).updatePadding(left = if (visible) resources.getDimensionPixelSize(R.dimen.place_cadran) else 0)
  }

  private fun afficherFavori(arrivee: Lieu) = findViewById<ImageButton>(R.id.favori).run {
    val garde = virage.carnet.favori(arrivee)
    setImageResource(if (garde) R.drawable.ic_favori_plein else R.drawable.ic_favori)
    contentDescription = getString(if (garde) R.string.retirer_favori else R.string.garder_favori)
  }

  private fun montrerSources() {
    val texte = AlertDialog.Builder(this).setTitle(R.string.sources).setMessage(getText(R.string.sources_detail))
      .setPositiveButton(R.string.fermer, null).show().findViewById<TextView>(android.R.id.message)
    texte?.movementMethod = LinkMovementMethod.getInstance()
  }

  private fun afficherLieux(lieux: List<Lieu>, message: Int?) {
    findViewById<TextView>(R.id.message).apply {
      isVisible = message != null
      message?.let(::setText)
    }
    findViewById<LinearLayout>(R.id.lieux).apply {
      removeAllViews()
      lieux.forEach { lieu ->
        val ligne = layoutInflater.inflate(R.layout.lieu, this, false)
        ligne.findViewById<TextView>(R.id.nom).text = lieu.nom
        ligne.findViewById<TextView>(R.id.precision).apply {
          text = lieu.detail
          isVisible = lieu.detail.isNotEmpty()
        }
        ligne.findViewById<TextView>(R.id.valeur).text = lieu.valeur
        ligne.findViewById<TextView>(R.id.eloignement).text = lieu.distanceM?.let(::texteDistance)
        ligne.setOnClickListener {
          val ajout = (depart.etat.value as? Etat.Recherche)?.pour != null
          depart.toucher(lieu)
          if (ajout) ouvrirParametres()
        }
        addView(ligne)
      }
    }
  }

  private fun afficherAccueil(actif: Boolean, enRoute: EnRoute?) {
    carte.tracer(listOfNotNull(enRoute?.trajet))
    carte.arriver(enRoute?.arrivee)
    carte.guider(enRoute != null)
    findViewById<View>(R.id.attente).isVisible = false
    findViewById<View>(R.id.trajets).isVisible = false
    val (titre, detail) = when {
      !autorisee -> getString(R.string.position_coupee) to getString(R.string.position_coupee_detail)
      enRoute?.trajet != null -> getString(R.string.vers, enRoute.arrivee.nom) to enRoute.trajet.run { "${texteDuree(totalS)}, ${texteDistance(distanceM)}" }
      actif -> getString(R.string.trajet) to getString(R.string.en_route_detail)
      else -> getString(R.string.pret) to getString(R.string.pret_detail)
    }
    ecrire(titre, detail)
    findViewById<View>(R.id.refus).isVisible = !autorisee
    bouton(if (actif) R.string.arreter else R.string.demarrer, autorisee, arret = actif)
  }

  private fun afficherChoix(choix: Etat.Choix) {
    val calcul = choix.trajets.isEmpty() && choix.message == null
    val detail = choix.message ?: when {
      calcul -> R.string.calcul
      choix.trajets.size > 1 -> R.string.deux_trajets
      choix.trajets.first().genre == HORS_RESEAU -> R.string.trajet_hors_reseau
      choix.trajets.first().peageCents == 0 -> R.string.un_trajet
      else -> R.string.un_trajet_peage
    }
    val preferences = PREFERENCES.filter { virage.reglages[it] }.joinToString { getString(it.titre).replaceFirstChar(Char::lowercase) }
    ecrire(choix.arrivee.nom, getString(detail) + if (preferences.isEmpty()) "" else "\n" + getString(R.string.preferences_actives, preferences))
    afficherFavori(choix.arrivee)
    findViewById<View>(R.id.refus).isVisible = false
    findViewById<View>(R.id.attente).isVisible = calcul
    bouton(
      when {
        choix.connexion -> R.string.se_connecter
        choix.message != null -> R.string.reessayer
        else -> R.string.partir
      },
      !calcul,
    )
    findViewById<LinearLayout>(R.id.trajets).apply {
      isVisible = choix.trajets.isNotEmpty()
      removeAllViews()
      choix.trajets.forEachIndexed { indice, trajet -> addView(ligneTrajet(this, trajet, indice, indice == choix.choisi)) }
    }
    carte.guider(false)
    carte.arriver(choix.arrivee)
    val nouveaux = carte.tracer(choix.trajets, choix.choisi)
    if (nouveaux && choix.trajets.isNotEmpty()) findViewById<View>(R.id.racine).doOnNextLayout { it.post(carte::cadrer) }
  }

  private fun ligneTrajet(liste: ViewGroup, trajet: Trajet, indice: Int, choisi: Boolean) =
    layoutInflater.inflate(R.layout.trajet, liste, false).apply {
      findViewById<TextView>(R.id.genre).apply {
        setText(titreTrajet(trajet))
        if (choisi) {
          setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_coche, 0, 0, 0)
          compoundDrawableTintList = getColorStateList(R.color.encre)
        }
      }
      findViewById<TextView>(R.id.couts).text = coutsTrajet(trajet).joinToString("\n")
      findViewById<TextView>(R.id.duree).text = texteDuree(trajet.totalS)
      findViewById<TextView>(R.id.distance).text = texteDistance(trajet.distanceM)
      backgroundTintList = getColorStateList(if (choisi) R.color.choix else R.color.papier_2)
      isSelected = choisi
      setOnClickListener { depart.choisir(indice) }
    }

  private fun ecrire(titre: String, detail: String) {
    findViewById<TextView>(R.id.titre).text = titre
    findViewById<TextView>(R.id.detail).text = detail
  }

  private fun bouton(texte: Int, visible: Boolean, arret: Boolean = false) = findViewById<Button>(R.id.trajet).run {
    isVisible = visible
    setText(texte)
    setTextColor(getColor(if (arret) R.color.danger else R.color.encre_inverse))
    backgroundTintList = getColorStateList(if (arret) R.color.danger_doux else R.color.encre)
  }
}
