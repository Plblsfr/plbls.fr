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

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false
  private var reprise: EnRoute? = null
  private var stationsVues = false
  private var cote: Int? = null
  private var auClavier = false
  private var serre = false
  private val enConduite get() = ServiceTrajet.enCours.value
  private val informe get() = enConduite || depart.etat.value == Etat.Accueil
  private val cadrans get() = listOf(R.id.cadran, R.id.cadran_haut).map { findViewById<Cadran>(it) }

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
        launch {
          virage.atteinte.collect {
            if (depart.etat.value is Etat.Choix) return@collect
            carte.arriver(virage.drapeau)
            ecrireAccueil()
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
    val feuille = findViewById<View>(R.id.feuille)
    val vide = findViewById<View>(R.id.vide)
    val colonne = if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) mettreEnColonne(racine, tete, panneau) else null
    var haut = 0
    var bords = Insets.NONE
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val clavier = marges.getInsets(WindowInsetsCompat.Type.ime())
      bords = barres
      auClavier = clavier.bottom > barres.bottom
      serre = auClavier && racine.height - barres.top - clavier.bottom < resources.getDimensionPixelSize(R.dimen.place_saisie)
      acces.updatePadding(top = barres.top, bottom = barres.bottom)
      if (colonne != null) {
        val largeur = barres.left + resources.getDimensionPixelSize(R.dimen.colonne)
        cote = largeur
        colonne.updateLayoutParams { width = largeur }
        colonne.updatePadding(left = barres.left, top = barres.top)
        panneau.updatePadding(bottom = basPanneau + barres.bottom)
        bas.updateLayoutParams<ViewGroup.MarginLayoutParams> { marginStart = largeur }
        findViewById<View>(R.id.retour).run {
          translationX = largeur.toFloat()
          translationY = barres.top.toFloat()
        }
        bas.updatePadding(right = barres.right, bottom = maxOf(barres.bottom, clavier.bottom))
        resultats.updatePadding(top = barres.top, right = barres.right + basPanneau, bottom = maxOf(barres.bottom, clavier.bottom))
        ouvrirLaFeuille()
        return@setOnApplyWindowInsetsListener marges
      }
      haut = barres.top + hauteurBarre
      tete.updatePadding(top = barres.top)
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      resultats.updatePadding(bottom = maxOf(barres.bottom, clavier.bottom))
      ouvrirLaFeuille()
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val zone = if (colonne == null) Rect(0, if (consigne.isVisible) consigne.bottom else haut, racine.width, if (vide.isVisible) feuille.top else bas.top + panneau.top)
      else Rect(colonne.width, bords.top, racine.width - bords.right, racine.height - bords.bottom)
      carte.marges(zone, racine.width, racine.height)
    }
  }

  private fun mettreEnColonne(racine: FrameLayout, tete: View, panneau: View) = LinearLayout(this).also { colonne ->
    val (resultats, retour) = listOf(R.id.resultats, R.id.retour).map { findViewById<View>(it) }
    listOf(tete, panneau, resultats, retour).forEach { (it.parent as ViewGroup).removeView(it) }
    resultats.setBackgroundResource(R.color.papier)
    val defile = ScrollView(this).apply {
      isVerticalScrollBarEnabled = false
      isFillViewport = true
      addView(FrameLayout(context).apply { addView(panneau, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM)) })
    }
    tete.updatePadding(bottom = resources.getDimensionPixelSize(R.dimen.marge_panneau) / 2)
    colonne.orientation = LinearLayout.VERTICAL
    colonne.addView(tete, LinearLayout.LayoutParams(-1, -2))
    colonne.addView(defile, LinearLayout.LayoutParams(-1, 0, 1f))
    val dessus = racine.indexOfChild(findViewById(R.id.bas)) + 1
    racine.addView(colonne, dessus, FrameLayout.LayoutParams(-2, -1))
    racine.addView(retour, dessus)
    racine.addView(resultats, dessus, FrameLayout.LayoutParams(-1, -1))
  }

  private fun ouvrirLaFeuille() {
    val etat = depart.etat.value
    val recherche = etat is Etat.Recherche || etat is Etat.Proches
    val partagee = recherche && (enConduite || (etat as? Etat.Proches)?.genre == Genre.CARBURANT)
    afficherAlerte(virage.proche.value)
    afficherOffre(virage.proposition.value)
    cote?.let {
      val bande = if (recherche && enConduite) resources.getDimensionPixelSize(R.dimen.bande_compteur) else 0
      findViewById<View>(R.id.resultats).updateLayoutParams<ViewGroup.MarginLayoutParams> { marginStart = it + bande }
      return
    }
    findViewById<View>(R.id.tete).setBackgroundResource(if (recherche && !partagee) R.color.papier else 0)
    findViewById<View>(R.id.vide).run {
      isVisible = partagee && !serre
      updateLayoutParams<LinearLayout.LayoutParams> {
        height = if (auClavier) resources.getDimensionPixelSize(R.dimen.hauteur_compteur) else 0
        weight = if (auClavier) 0f else 2f
      }
    }
    findViewById<View>(R.id.feuille).run {
      setBackgroundResource(if (partagee) R.drawable.panneau else 0)
      isClickable = recherche
      updateLayoutParams<LinearLayout.LayoutParams> {
        height = if (recherche) 0 else ViewGroup.LayoutParams.WRAP_CONTENT
        weight = if (recherche) 3f else 0f
      }
    }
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
      findViewById<View>(puce).setOnClickListener { depart.montrer(genre, surTrajet = genre == Genre.CARBURANT && virage.guidage.value != null) }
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
      depart.chercher("", carte.derniere)
      if ((carte.derniere?.speed ?: 0f) < ARRET_VITESSE) ouvrirClavier()
    }
    findViewById<View>(R.id.arreter).setOnClickListener { virage.arreterLeTrajet() }
    findViewById<View>(R.id.garer).setOnClickListener { depart.montrer(Genre.PARKING) }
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
        choix == null -> {
          virage.atteinte.value = null
          ServiceTrajet.demarrer(this)
        }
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
    if (etat !is Etat.Recherche) fermerLaSaisie()
    ouvrirLaFeuille()
    reduireLaConsigne(etat != Etat.Accueil)
    listOf(R.id.resultats, R.id.quitter).forEach { findViewById<View>(it).isVisible = recherche }
    listOf(R.id.marque, R.id.parametres).forEach { findViewById<View>(it).isVisible = !recherche }
    findViewById<View>(R.id.favori).isVisible = choix != null
    findViewById<View>(R.id.arreter).isVisible = actif && choix == null
    findViewById<View>(R.id.retour).isVisible = choix != null
    findViewById<View>(R.id.recentrer).isVisible = choix?.trajets.isNullOrEmpty()
    findViewById<View>(R.id.effacer).isVisible = findViewById<EditText>(R.id.recherche).text.isNotEmpty()
    if (etat is Etat.Recherche) afficherLieux(etat.lieux, etat.message)
    if (proches != null) afficherLieux(proches.lieux, proches.message)
    afficherFiltre(etat)
    if (choix != null) afficherChoix(choix) else afficherAccueil(actif, enRoute)
    afficherReprise()
  }

  private fun fermerLaSaisie() {
    findViewById<EditText>(R.id.recherche).run {
      clearFocus()
      if (text.isNotEmpty()) text.clear()
    }
    clavier().hide(WindowInsetsCompat.Type.ime())
  }

  private fun reduireLaConsigne(reduite: Boolean) {
    val signe = resources.getDimensionPixelSize(if (reduite) R.dimen.signe_reduit else R.dimen.signe)
    findViewById<View>(R.id.signe).updateLayoutParams {
      width = signe
      height = signe
    }
    findViewById<View>(R.id.manoeuvre).run { updatePadding(top = signe / 4, bottom = signe / 4) }
    findViewById<TextView>(R.id.dans).textSize = if (reduite) 24f else 34f
    findViewById<TextView>(R.id.rue).maxLines = if (reduite) 1 else 2
  }

  private fun afficherReprise() = findViewById<Button>(R.id.reprendre).run {
    val route = reprise
    isVisible = route != null && autorisee && depart.etat.value == Etat.Accueil
    if (route != null) text = getString(R.string.reprendre_vers, route.arrivee.nom)
  }

  private fun afficherGuidage(guidage: Guidage?) {
    val etat = depart.etat.value
    val visible = guidage != null && etat == Etat.Accueil
    findViewById<View>(R.id.consigne).isVisible = guidage != null
    listOf(R.id.son, R.id.stations, R.id.chercher).forEach { findViewById<View>(it).isVisible = visible }
    findViewById<Button>(R.id.etape).run {
      val etape = virage.etapeRestante
      isVisible = visible && etape != null
      if (etape != null) text = getString(R.string.retirer_cette_etape, etape.nom)
    }
    afficherCadran()
    findViewById<View>(R.id.puces).isVisible = if (etat is Etat.Recherche) enConduite && etat.derniers && etat.pour == null else !visible && etat == Etat.Accueil
    afficherAlerte(virage.proche.value)
    afficherOffre(virage.proposition.value)
    afficherLimite(virage.vitesse.value)
    findViewById<View>(R.id.barre).isVisible = !visible && etat !is Etat.Choix
    if (guidage != null && !virage.enVoiture) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    ecrireAccueil()
    if (guidage == null) return
    findViewById<ImageView>(R.id.signe).run {
      if (guidage.horsRoute) setImageResource(R.drawable.ic_recentrer) else setImageIcon(image(guidage.prochaine).toIcon(context))
    }
    findViewById<TextView>(R.id.dans).text = titreConsigne(guidage)
    findViewById<TextView>(R.id.rue).text = texteConsigne(guidage)
    findViewById<ImageView>(R.id.voies).run {
      val voies = guidage.voies
      isVisible = visible && voies.isNotEmpty()
      setImageBitmap(if (voies.isEmpty()) null else dessinerVoies(voies))
      contentDescription = if (voies.isEmpty()) null else texteVoies(voies)
    }
    val suivante = guidage.suivante.takeUnless { guidage.horsRoute || guidage.arrive }
    findViewById<View>(R.id.ensuite).isVisible = visible && suivante != null
    suivante?.let {
      findViewById<ImageView>(R.id.signe_ensuite).setImageIcon(image(it).toIcon(this))
      findViewById<TextView>(R.id.rue_ensuite).text = texteManoeuvre(it)
    }
  }

  private fun ecrireAccueil() {
    val etat = depart.etat.value
    if (etat is Etat.Choix) return
    val guidage = virage.guidage.value
    val route = virage.enRoute.value
    val atteinte = virage.atteinte.value.takeIf { autorisee && guidage == null }
    val (titre, detail) = when {
      !autorisee -> getString(R.string.position_coupee) to getString(R.string.position_coupee_detail)
      guidage != null -> texteHeure(guidage.heure) to detailTrajet(guidage)
      route?.trajet != null -> getString(R.string.vers, route.arrivee.nom) to route.trajet.run { "${texteDuree(totalS)}, ${texteDistance(distanceM)}" }
      atteinte != null -> getString(R.string.arrive) to atteinte.nom
      enConduite -> getString(R.string.trajet) to getString(R.string.en_route_detail)
      else -> getString(R.string.pret) to getString(R.string.pret_detail)
    }
    ecrire(titre, detail)
    findViewById<View>(R.id.garer).isVisible = atteinte != null
  }

  private fun detailTrajet(guidage: Guidage): String {
    val reste = "${texteDuree(guidage.resteS)}, ${texteDistance(guidage.resteM)}"
    val retard = virage.circulation.retardS.value
    return if (retard < 60) reste else getString(R.string.retard_trafic, reste, texteDuree(retard))
  }

  private fun afficherAlerte(proche: Proche?) {
    findViewById<View>(R.id.alerte).isVisible = proche != null && !proche.zone && informe && !serre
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
    findViewById<View>(R.id.offre).isVisible = offre != null && informe && !serre
    val trajet = offre?.route?.trajet ?: return
    findViewById<TextView>(R.id.offre_arrivee).text = arriveeTrajet(trajet, offre.faite)
    findViewById<TextView>(R.id.offre_gain).text = texteOffre(offre)
  }

  private suspend fun proposer(offre: Proposition?) {
    afficherOffre(offre)
    if (depart.etat.value !is Etat.Choix) dessinerLaCarte()
    if (offre == null) return carte.comparer(null)
    val carteOffre = findViewById<View>(R.id.offre)
    if (depart.etat.value == Etat.Accueil && carteOffre.isVisible) carteOffre.doOnNextLayout { it.post { carte.comparer(offre, if (cote == null) it.bottom else 0) } }
    val temps = findViewById<ProgressBar>(R.id.offre_temps)
    temps.max = PROPOSITION_MS.toInt()
    while (true) {
      temps.progress = (offre.jusqua - System.currentTimeMillis()).toInt().coerceAtLeast(0)
      delay(COMPTE_MS)
    }
  }

  private fun dessinerLaCarte() {
    val offre = virage.proposition.value
    val stations = (depart.etat.value as? Etat.Proches)?.takeIf { it.genre == Genre.CARBURANT }?.lieux.orEmpty().etiqueter()
    carte.tracer(listOfNotNull(virage.enRoute.value?.trajet, offre?.route?.trajet))
    val nouvelles = carte.etiqueter(stations.ifEmpty { etiqueterOffre(offre) })
    if (stations.isNotEmpty()) {
      stationsVues = true
      if (nouvelles) findViewById<View>(R.id.racine).doOnNextLayout { it.post { carte.cadrer(carte.autour(stations.map(Etiquette::lieu))) } }
    } else if (stationsVues && depart.etat.value == Etat.Accueil) {
      stationsVues = false
      carte.recentrer()
    }
  }

  private fun afficherLimite(etat: Vitesse?) = cadrans.forEach { it.limiter(etat) }

  private fun afficherAlertes() {
    carte.signaler(virage.bulletin.value?.alertes.orEmpty())
    afficherLimite(virage.vitesse.value)
    afficherCadran()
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
    findViewById<View>(R.id.oublier).isVisible = derniers && recherche.pour == null && !enConduite
    findViewById<View>(R.id.sources).isVisible = !enConduite
    findViewById<View>(R.id.filtre).isVisible = proches?.genre == Genre.CARBURANT
    if (proches?.genre != Genre.CARBURANT) return
    findViewById<LinearLayout>(R.id.essences).puces(Essence.entries, proches.essence, Essence::nom) { depart.montrer(Genre.CARBURANT, it, proches.surTrajet) }
  }

  private fun afficherSon(muette: Boolean) = findViewById<ImageButton>(R.id.son).run {
    setImageResource(if (muette) R.drawable.ic_muet else R.drawable.ic_son)
    contentDescription = getString(if (muette) R.string.remettre_voix else R.string.couper_voix)
  }

  private fun afficherVitesse(position: Location) {
    cadrans.forEach { it.montrer(position, virage.vitesse.value) }
    afficherCadran()
  }

  private fun afficherCadran() {
    val visible = informe && carte.derniere != null && virage.cadranVisible()
    cadrans.forEach { it.isVisible = visible }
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
    dessinerLaCarte()
    carte.arriver(virage.drapeau)
    carte.guider(enRoute != null)
    findViewById<View>(R.id.attente).isVisible = false
    findViewById<View>(R.id.trajets).isVisible = false
    findViewById<View>(R.id.refus).isVisible = !autorisee
    bouton(R.string.demarrer, autorisee && !actif, discret = true)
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
    listOf(R.id.refus, R.id.garer).forEach { findViewById<View>(it).isVisible = false }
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
    carte.etiqueter(etiqueter(choix.trajets, choix.choisi))
    if (choix.trajets.isEmpty() && virage.guidage.value != null) return
    carte.guider(false)
    val vise = carte.viser(choix.arrivee)
    val nouveaux = carte.tracer(choix.trajets, choix.choisi)
    if (vise || nouveaux && choix.trajets.isNotEmpty()) findViewById<View>(R.id.racine).doOnNextLayout { it.post { carte.cadrer() } }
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

  private fun bouton(texte: Int, visible: Boolean, discret: Boolean = false) = findViewById<Button>(R.id.trajet).run {
    isVisible = visible
    setText(texte)
    setTextColor(getColor(if (discret) R.color.encre else R.color.encre_inverse))
    backgroundTintList = getColorStateList(if (discret) R.color.papier_3 else R.color.encre)
  }
}
