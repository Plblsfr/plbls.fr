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
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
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
import androidx.core.view.children
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

private const val COMPTE_MS = 500L
private const val PART_CARTE = 45

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false
  private var reprise: EnRoute? = null
  private var listeBasse = false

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
        launch {
          virage.aReprendre().collect {
            reprise = it
            afficherReprise()
          }
        }
        launch { virage.vitesse.collect(::afficherLimite) }
        launch { virage.proche.collect(::afficherAlerte) }
        launch { virage.proposition.collectLatest(::proposer) }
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
    val resultats = findViewById<View>(R.id.resultats)
    val acces = findViewById<View>(R.id.acces)
    val hauteurBarre = resources.getDimensionPixelSize(R.dimen.hauteur_barre)
    val basPanneau = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    val tete = findViewById<View>(R.id.tete)
    val consigne = findViewById<View>(R.id.consigne).apply { clipToOutline = true }
    val flottants = listOf(R.id.tete, R.id.retour).map { findViewById<View>(it) }
    val colonne = if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) mettreEnColonne(racine, tete, panneau) else null
    var haut = 0
    var bords = Insets.NONE
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val clavier = marges.getInsets(WindowInsetsCompat.Type.ime())
      bords = barres
      acces.updatePadding(top = barres.top, bottom = barres.bottom)
      if (colonne != null) {
        val cote = barres.left + resources.getDimensionPixelSize(R.dimen.colonne)
        colonne.updateLayoutParams { width = cote }
        colonne.updatePadding(left = barres.left, top = barres.top)
        panneau.updatePadding(bottom = basPanneau + barres.bottom)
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
      resultats.updatePadding(top = if (listeBasse) basPanneau else haut, bottom = maxOf(barres.bottom, clavier.bottom))
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val zone = if (colonne == null) Rect(0, if (consigne.isVisible) tete.y.toInt() + consigne.bottom else haut, racine.width, if (listeBasse) resultats.top else bas.top + panneau.top)
      else Rect(colonne.width, bords.top, racine.width - bords.right, racine.height - bords.bottom)
      carte.marges(zone, racine.width, racine.height)
    }
  }

  private fun mettreEnColonne(racine: FrameLayout, tete: View, panneau: View) = LinearLayout(this).also { colonne ->
    listOf(tete, panneau).forEach { (it.parent as ViewGroup).removeView(it) }
    val defile = ScrollView(this).apply {
      isVerticalScrollBarEnabled = false
      isFillViewport = true
      addView(FrameLayout(context).apply { addView(panneau, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM)) })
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
    findViewById<View>(R.id.chercher).setOnClickListener {
      findViewById<View>(R.id.barre).isVisible = true
      ouvrirClavier()
    }
    findViewById<View>(R.id.reprendre).setOnClickListener { reprise?.let(depart::reprendre) }
    findViewById<View>(R.id.etape).setOnClickListener { retirerEtape() }
    findViewById<View>(R.id.stations).setOnClickListener { depart.montrer(Genre.CARBURANT, surTrajet = true) }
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
    carte.auToucher { rang ->
      when (val etat = depart.etat.value) {
        is Etat.Choix -> depart.choisir(rang)
        is Etat.Proches -> etat.lieux.getOrNull(rang)?.let(depart::toucher)
        else -> Unit
      }
    }
    carte.auAppuiLong {
      val etat = depart.etat.value
      if (virage.guidage.value == null && (etat == Etat.Accueil || etat is Etat.Choix)) depart.viser(it.latitude, it.longitude)
    }
    retourSysteme = onBackPressedDispatcher.addCallback(this, false) { quitter() }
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
    retourSysteme.isEnabled = etat != Etat.Accueil
    listOf(R.id.resultats, R.id.quitter).forEach { findViewById<View>(it).isVisible = recherche }
    listOf(R.id.marque, R.id.parametres).forEach { findViewById<View>(it).isVisible = !recherche }
    findViewById<View>(R.id.favori).isVisible = choix != null
    findViewById<View>(R.id.barre).isVisible = choix == null
    findViewById<View>(R.id.retour).isVisible = choix != null
    findViewById<View>(R.id.recentrer).isVisible = choix?.trajets.isNullOrEmpty()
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
    afficherEtiquettes(etat)
    afficherReprise()
  }

  private fun afficherReprise() = findViewById<Button>(R.id.reprendre).run {
    val route = reprise
    isVisible = route != null && autorisee && depart.etat.value == Etat.Accueil
    if (route != null) text = getString(R.string.reprendre_vers, route.arrivee.nom)
  }

  private fun afficherGuidage(guidage: Guidage?) {
    val visible = guidage != null && depart.etat.value == Etat.Accueil
    listOf(R.id.consigne, R.id.son, R.id.stations, R.id.chercher).forEach { findViewById<View>(it).isVisible = visible }
    findViewById<Button>(R.id.etape).run {
      val etape = virage.etapeRestante
      isVisible = visible && etape != null
      if (etape != null) text = getString(R.string.retirer_cette_etape, etape.nom)
    }
    afficherCadran()
    findViewById<View>(R.id.puces).isVisible = !visible && depart.etat.value == Etat.Accueil
    afficherAlerte(virage.proche.value)
    afficherOffre(virage.proposition.value)
    afficherLimite(virage.vitesse.value)
    findViewById<View>(R.id.barre).isVisible = !visible && depart.etat.value !is Etat.Choix
    if (guidage != null && !virage.enVoiture) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    if (guidage == null || !visible) return
    findViewById<ImageView>(R.id.signe).run {
      if (guidage.horsRoute) setImageResource(R.drawable.ic_recentrer) else setImageIcon(image(guidage.prochaine).toIcon(context))
    }
    findViewById<TextView>(R.id.dans).text = titreConsigne(guidage)
    findViewById<TextView>(R.id.rue).text = texteConsigne(guidage)
    findViewById<ImageView>(R.id.voies).run {
      val voies = guidage.voies
      isVisible = voies.isNotEmpty()
      setImageBitmap(if (voies.isEmpty()) null else dessinerVoies(voies))
      contentDescription = if (voies.isEmpty()) null else texteVoies(voies)
    }
    val suivante = guidage.suivante.takeUnless { guidage.horsRoute || guidage.arrive }
    findViewById<View>(R.id.ensuite).isVisible = suivante != null
    suivante?.let {
      findViewById<ImageView>(R.id.signe_ensuite).setImageIcon(image(it).toIcon(this))
      findViewById<TextView>(R.id.rue_ensuite).text = texteManoeuvre(it)
    }
    ecrire(texteHeure(guidage.heure), detailTrajet(guidage))
  }

  private fun detailTrajet(guidage: Guidage): String {
    val reste = "${texteDuree(guidage.resteS)}, ${texteDistance(guidage.resteM)}"
    val retard = virage.circulation.retardS.value
    return if (retard < 60) reste else getString(R.string.retard_trafic, reste, texteDuree(retard))
  }

  private fun afficherAlerte(proche: Proche?) {
    findViewById<View>(R.id.alerte).isVisible = proche != null && !proche.zone && depart.etat.value == Etat.Accueil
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

  private fun afficherOffre(offre: Proposition?) {
    findViewById<View>(R.id.offre).isVisible = offre != null && depart.etat.value == Etat.Accueil
    val trajet = offre?.route?.trajet ?: return
    findViewById<TextView>(R.id.offre_arrivee).text = arriveeTrajet(trajet, offre.faite)
    findViewById<TextView>(R.id.offre_gain).text = texteOffre(offre)
  }

  private suspend fun proposer(offre: Proposition?) {
    afficherOffre(offre)
    if (depart.etat.value == Etat.Accueil) {
      carte.suivre(virage.enRoute.value, offre)
      carte.etiqueter(etiqueterOffre(offre))
    }
    if (offre == null) return carte.comparer(null)
    val carteOffre = findViewById<View>(R.id.offre)
    if (carteOffre.isVisible) carteOffre.doOnNextLayout { it.post { carte.comparer(offre, findViewById<View>(R.id.tete).y.toInt() + it.bottom) } }
    val temps = findViewById<ProgressBar>(R.id.offre_temps)
    temps.max = PROPOSITION_MS.toInt()
    while (true) {
      temps.progress = (offre.jusqua - System.currentTimeMillis()).toInt().coerceAtLeast(0)
      delay(COMPTE_MS)
    }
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
    findViewById<View>(R.id.cadran).isVisible = depart.etat.value == Etat.Accueil && carte.derniere != null && virage.cadranVisible()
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
          text = listOf(lieu.detail, lieu.note).filter(String::isNotEmpty).joinToString("\n")
          isVisible = text.isNotEmpty()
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
    carte.suivre(enRoute, virage.proposition.value)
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
    val vise = carte.viser(choix.arrivee)
    val nouveaux = carte.tracer(choix.trajets, choix.choisi)
    if (vise || nouveaux && choix.trajets.isNotEmpty()) findViewById<View>(R.id.racine).doOnNextLayout { it.post { carte.cadrer() } }
  }

  private fun afficherEtiquettes(etat: Etat) {
    val stations = (etat as? Etat.Proches)?.takeIf { it.genre == Genre.CARBURANT }?.lieux
    val baisser = stations != null && resources.configuration.orientation == Configuration.ORIENTATION_PORTRAIT
    val nouvelles = carte.etiqueter(
      when (etat) {
        is Etat.Choix -> etiqueter(etat.trajets, etat.choisi)
        Etat.Accueil -> etiqueterOffre(virage.proposition.value)
        else -> stations.orEmpty().etiqueter()
      },
    )
    val racine = findViewById<View>(R.id.racine)
    if (baisser != listeBasse) {
      listeBasse = baisser
      findViewById<View>(R.id.resultats).run {
        setBackgroundResource(if (baisser) R.drawable.panneau else R.color.papier)
        updateLayoutParams<ViewGroup.MarginLayoutParams> { topMargin = if (baisser) resources.displayMetrics.heightPixels * PART_CARTE / 100 else 0 }
      }
      ViewCompat.requestApplyInsets(racine)
      if (!baisser && etat == Etat.Accueil) carte.recentrer()
    }
    if (baisser && nouvelles && stations.isNotEmpty()) racine.doOnNextLayout { it.post { carte.cadrer(carte.autour(stations.etiqueter().map(Etiquette::lieu))) } }
  }

  private fun ligneTrajet(liste: ViewGroup, trajet: Trajet, indice: Int, choisi: Boolean) =
    layoutInflater.inflate(R.layout.trajet, liste, false).apply {
      val connu = trajet.genre != HORS_RESEAU
      findViewById<TextView>(R.id.arrivee).apply {
        text = arriveeTrajet(trajet)
        if (choisi) {
          setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_coche, 0, 0, 0)
          compoundDrawableTintList = getColorStateList(R.color.encre)
        }
      }
      findViewById<TextView>(R.id.total).text = if (connu) texteTotal(trajet.totalCents) else ""
      findViewById<TextView>(R.id.genre).text = getString(R.string.genre_duree_distance, getString(titreTrajet(trajet)), texteDuree(trajet.totalS), texteDistance(trajet.distanceM))
      findViewById<TextView>(R.id.couts).text = (if (connu) etatTrajet(trajet) + detailCouts(trajet) else coutsTrajet(trajet)).joinToString("\n")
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
