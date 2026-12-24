package fr.plbls.virage

import android.Manifest
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Rect
import android.location.Location
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.method.LinkMovementMethod
import android.text.style.ImageSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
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
import androidx.core.view.setPadding
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

private const val RECENTS = 2
private const val GROS_TEXTE = 1.15f

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false
  private var positionPlusTard = false
  private var refusDefinitif = false
  private var ajoutDesParametres = false
  private var reprise: EnRoute? = null

  private val demandePosition = registerForActivityResult(RequestMultiplePermissions()) {
    if (refusDefinitif && !positionAutorisee() && !shouldShowRequestPermissionRationale(Manifest.permission.ACCESS_FINE_LOCATION)) ouvrirReglages()
  }
  private val demandeNotifications = registerForActivityResult(RequestPermission()) {}
  private val parametres = registerForActivityResult(StartActivityForResult()) { retour ->
    retour.data?.getStringExtra(AJOUTER)?.let {
      definir(Repere.valueOf(it))
      ajoutDesParametres = true
    }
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
    poserLesRaccourcis()
    ecouterLesBoutons()
    ecouterLaRecherche()
    autorisee = positionAutorisee()
    afficherAcces(virage.accessible())
    if (savedInstanceState == null) intent?.data?.let(depart::connecter)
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
        launch { virage.proposition.collect(::afficherOffre) }
        launch { virage.bulletin.collect { afficherAlertes() } }
        launch { virage.carnet.derniers.collect { afficherRecents() } }
        launch { virage.voix.muette.collect(::afficherSon) }
        launch { virage.voix.absente.collect { if (it) Toast.makeText(this@EcranTelephone, R.string.voix_absente, Toast.LENGTH_LONG).show() } }
        if (autorisee) {
          var situee = false
          virage.positions.collect {
            if (!situee) afficherRecents()
            situee = true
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
    val flottants = listOf(R.id.tete, R.id.retour, R.id.parametres).map { findViewById<View>(it) }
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
        findViewById<View>(R.id.parametres).run {
          translationX = -barres.right.toFloat()
          translationY = barres.top.toFloat()
        }
        bas.updatePadding(right = barres.right, bottom = barres.bottom)
        resultats.updatePadding(top = barres.top, right = barres.right + basPanneau, bottom = maxOf(barres.bottom, clavier.bottom))
        return@setOnApplyWindowInsetsListener marges
      }
      haut = barres.top + hauteurBarre
      flottants.forEach { it.translationY = barres.top.toFloat() }
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      resultats.updatePadding(top = haut, bottom = maxOf(barres.bottom, clavier.bottom))
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val zone = if (colonne == null) Rect(0, if (consigne.isVisible) tete.y.toInt() + consigne.bottom else haut, racine.width, bas.top + panneau.top)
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

  private fun poserLesRaccourcis() = listOf(R.id.raccourcis, R.id.raccourcis_recherche).forEach { grille ->
    findViewById<GridLayout>(grille).run {
      if (resources.configuration.fontScale > GROS_TEXTE) columnCount = 2
      Repere.entries.forEach { repere ->
        val raccourci = raccourci(this, if (repere == Repere.FAVORI) repere.liste else repere.nom, repere.icone) { ouvrir(repere) }
        raccourci.setOnLongClickListener { proposer(it, R.string.modifier, ::ouvrirParametres) }
      }
      Genre.entries.forEach { genre -> raccourci(this, genre.titre, genre.sorte.icone) { depart.montrer(genre) } }
    }
  }

  private fun raccourci(grille: GridLayout, nom: Int, icone: Int, toucher: () -> Unit): Button {
    val bouton = layoutInflater.inflate(R.layout.raccourci, grille, false) as Button
    val image = checkNotNull(getDrawable(icone)).apply {
      setTint(getColor(R.color.encre))
      setBounds(0, 0, intrinsicWidth, intrinsicHeight)
    }
    bouton.contentDescription = getString(nom)
    bouton.text = SpannableStringBuilder("  ").append(getString(nom)).apply {
      setSpan(ImageSpan(image, ImageSpan.ALIGN_CENTER), 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }
    bouton.setOnClickListener {
      fermerLaSaisie()
      toucher()
    }
    grille.addView(bouton)
    return bouton
  }

  private fun ouvrir(repere: Repere) {
    val lieux = virage.carnet.lieux(repere)
    when {
      lieux.isEmpty() -> definir(repere)
      lieux.size == 1 && repere != Repere.FAVORI -> depart.aller(lieux.first())
      else -> depart.lister(repere)
    }
  }

  private fun proposer(vue: View, action: Int, faire: () -> Unit): Boolean {
    PopupMenu(this, vue, Gravity.END).run {
      menu.add(action).setOnMenuItemClickListener {
        faire()
        true
      }
      show()
    }
    return true
  }

  private fun ecouterLesBoutons() {
    findViewById<View>(R.id.recentrer).setOnClickListener { carte.recentrer() }
    findViewById<View>(R.id.sources).setOnClickListener { montrerSources() }
    findViewById<View>(R.id.son).setOnClickListener { virage.voix.basculer() }
    findViewById<View>(R.id.refus).setOnClickListener { demanderPosition() }
    findViewById<View>(R.id.retour).setOnClickListener { quitter() }
    findViewById<View>(R.id.parametres).setOnClickListener { ouvrirParametres() }
    findViewById<View>(R.id.favori).setOnClickListener {
      val arrivee = (depart.etat.value as? Etat.Choix)?.arrivee ?: return@setOnClickListener
      virage.carnet.run { if (favori(arrivee)) retirer(Repere.FAVORI, arrivee) else garder(Repere.FAVORI, arrivee) }
      afficherFavori(arrivee)
    }
    listOf(R.id.chercher, R.id.aller).forEach { bouton -> findViewById<View>(bouton).setOnClickListener { ouvrirClavier() } }
    findViewById<View>(R.id.libre).setOnClickListener {
      ServiceTrajet.demarrer(this)
      demanderNotifications()
    }
    findViewById<View>(R.id.reprendre).setOnClickListener { reprise?.let(depart::reprendre) }
    findViewById<View>(R.id.etape).setOnClickListener { retirerEtape() }
    findViewById<View>(R.id.stations).setOnClickListener { depart.montrer(Genre.CARBURANT, surTrajet = true) }
    findViewById<View>(R.id.oublier).setOnClickListener {
      if ((depart.etat.value as? Etat.Recherche)?.annuler == null) depart.oublier() else depart.annuler()
    }
    findViewById<View>(R.id.relancer).setOnClickListener {
      if ((depart.etat.value as? Etat.Recherche)?.panne?.connexion == true) connecter()
      else depart.chercher(findViewById<EditText>(R.id.recherche).text.toString(), carte.derniere)
    }
    findViewById<View>(R.id.prendre).setOnClickListener { virage.accepterDetour() }
    findViewById<View>(R.id.ignorer).setOnClickListener { virage.proposition.value = null }
    findViewById<View>(R.id.connexion).setOnClickListener { connecter() }
    findViewById<View>(R.id.entrer).setOnClickListener { if (virage.accessible()) demanderPosition() else connecter() }
    findViewById<View>(R.id.plus_tard).setOnClickListener {
      positionPlusTard = true
      afficherAcces(virage.accessible())
    }
    findViewById<View>(R.id.quitter).setOnClickListener { quitter() }
    findViewById<View>(R.id.trajet).setOnClickListener {
      val choix = depart.etat.value as? Etat.Choix
      when {
        choix == null -> virage.arreterLeTrajet()
        choix.connexion -> connecter()
        choix.trajets.isEmpty() -> depart.aller(choix.arrivee)
        else -> partir(choix)
      }
    }
    carte.auAppuiLong {
      val etat = depart.etat.value
      if (virage.guidage.value == null && (etat == Etat.Accueil || etat is Etat.Choix)) depart.viser(it.latitude, it.longitude)
    }
    retourSysteme = onBackPressedDispatcher.addCallback(this, false) { quitter() }
  }

  private fun ouvrirParametres() = parametres.launch(Intent(this, EcranParametres::class.java))

  private fun ouvrirReglages() =
    startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))

  private fun demanderPosition() {
    refusDefinitif = virage.reglages.positionDemandee && !shouldShowRequestPermissionRationale(Manifest.permission.ACCESS_FINE_LOCATION)
    virage.reglages.positionDemandee = true
    demandePosition.launch(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION))
  }

  private fun demanderNotifications() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    val notifications = Manifest.permission.POST_NOTIFICATIONS
    if (checkSelfPermission(notifications) == PackageManager.PERMISSION_GRANTED || shouldShowRequestPermissionRationale(notifications)) return
    demandeNotifications.launch(notifications)
  }

  private fun definir(repere: Repere) {
    ajoutDesParametres = false
    depart.definir(repere)
    ouvrirClavier()
  }

  private fun ouvrirClavier() {
    findViewById<View>(R.id.barre).isVisible = true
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

  private fun fermerLaSaisie() = findViewById<EditText>(R.id.recherche).let { champ ->
    champ.clearFocus()
    champ.text.clear()
    clavier().hide(WindowInsetsCompat.Type.ime())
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
    demanderNotifications()
  }

  private fun afficherAcces(ouvert: Boolean) {
    val position = ouvert && !autorisee && !virage.reglages.positionDemandee && !positionPlusTard
    val acces = findViewById<View>(R.id.acces)
    acces.isVisible = !ouvert || position
    findViewById<ViewGroup>(R.id.racine).children.filter { it != acces }.forEach {
      it.importantForAccessibility = if (acces.isVisible) View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
    }
    if (!acces.isVisible) return
    clavier().hide(WindowInsetsCompat.Type.ime())
    findViewById<ImageView>(R.id.acces_image).run {
      setImageResource(if (position) R.drawable.ic_lieu else R.drawable.logo)
      imageTintList = if (position) getColorStateList(R.color.violet) else null
      setPadding(resources.getDimensionPixelSize(if (position) R.dimen.marge_signe else R.dimen.marge_panneau))
    }
    findViewById<TextView>(R.id.acces_titre).setText(if (position) R.string.position_titre else R.string.acces_titre)
    findViewById<TextView>(R.id.acces_detail).setText(if (position) R.string.position_detail else R.string.acces_detail)
    findViewById<Button>(R.id.entrer).setText(if (position) R.string.position_autoriser else R.string.se_connecter)
    findViewById<View>(R.id.acces_reserve).isVisible = !position
    findViewById<View>(R.id.plus_tard).isVisible = position
  }

  private fun afficher(etat: Etat, actif: Boolean, enRoute: EnRoute?) {
    val proches = etat as? Etat.Proches
    val recherche = etat is Etat.Recherche || proches != null
    val choix = etat as? Etat.Choix
    retourSysteme.isEnabled = etat != Etat.Accueil
    listOf(R.id.resultats, R.id.barre).forEach { findViewById<View>(it).isVisible = recherche }
    findViewById<View>(R.id.favori).isVisible = choix != null
    findViewById<View>(R.id.retour).isVisible = choix != null
    findViewById<View>(R.id.recentrer).isVisible = choix?.trajets.isNullOrEmpty()
    findViewById<EditText>(R.id.recherche).let { champ ->
      findViewById<View>(R.id.effacer).isVisible = recherche && champ.text.isNotEmpty()
      if (!recherche && (champ.hasFocus() || champ.text.isNotEmpty())) fermerLaSaisie()
    }
    if (etat is Etat.Recherche) afficherLieux(etat.lieux, etat.message, etat.liste?.icone, retirables = etat.derniers && etat.pour == null)
    if (proches != null) afficherLieux(proches.lieux, proches.message)
    afficherFiltre(etat)
    if (choix != null) afficherChoix(choix) else afficherAccueil(actif, enRoute)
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
    findViewById<View>(R.id.parametres).isVisible = !visible && depart.etat.value == Etat.Accueil
    afficherAlerte(virage.proche.value)
    afficherOffre(virage.proposition.value)
    afficherLimite(virage.vitesse.value)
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
    offre?.let { findViewById<TextView>(R.id.offre_gain).text = virage.texteOffre(it) }
  }

  private fun afficherLimite(etat: Vitesse?) = findViewById<Cadran>(R.id.cadran).limiter(etat)

  private fun afficherAlertes() {
    carte.signaler(virage.bulletin.value?.alertes.orEmpty(), virage.reserveAlertes())
  }

  private fun afficherFiltre(etat: Etat) {
    val proches = etat as? Etat.Proches
    val recherche = etat as? Etat.Recherche
    val ouverture = recherche?.derniers == true && recherche.pour == null
    val annulable = recherche?.annuler != null
    val derniers = recherche?.derniers == true && (recherche.lieux.isNotEmpty() || annulable)
    findViewById<View>(R.id.connexion).isVisible = proches?.connexion == true
    val titre = when {
      proches != null -> if (proches.surTrajet) R.string.stations_trajet else proches.genre.titre
      recherche?.pour != null -> recherche.pour.demande
      recherche?.liste != null -> recherche.liste.liste
      else -> R.string.derniers.takeIf { derniers }
    }
    findViewById<View>(R.id.titre_liste).isVisible = titre != null
    titre?.let(findViewById<TextView>(R.id.titre_proches)::setText)
    findViewById<Button>(R.id.oublier).run {
      isVisible = derniers && ouverture
      setText(if (annulable) R.string.annuler else R.string.oublier)
    }
    listOf(R.id.raccourcis_recherche, R.id.sources).forEach { findViewById<View>(it).isVisible = ouverture }
    findViewById<View>(R.id.lignes_attente).isVisible = recherche?.attente == true
    afficherPanne(recherche?.panne)
    findViewById<View>(R.id.filtre).isVisible = proches?.genre == Genre.CARBURANT
    if (proches?.genre != Genre.CARBURANT) return
    findViewById<LinearLayout>(R.id.essences).puces(Essence.entries, proches.essence, Essence::nom) { depart.montrer(Genre.CARBURANT, it, proches.surTrajet) }
  }

  private fun afficherPanne(panne: Panne?) {
    findViewById<View>(R.id.panne).isVisible = panne != null
    if (panne == null) return
    findViewById<TextView>(R.id.panne_titre).setText(panne.titre)
    findViewById<TextView>(R.id.panne_detail).setText(panne.detail)
    findViewById<Button>(R.id.relancer).setText(if (panne.connexion) R.string.se_connecter else R.string.reessayer)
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

  private fun afficherLieux(lieux: List<Lieu>, message: Int?, icone: Int? = null, retirables: Boolean = false) {
    findViewById<TextView>(R.id.message).apply {
      isVisible = message != null
      message?.let(::setText)
    }
    remplir(R.id.lieux, lieux, icone, retirables)
  }

  private fun afficherRecents() {
    val derniers = virage.carnet.derniers.value
    findViewById<View>(R.id.astuce).isVisible = derniers.isEmpty()
    remplir(R.id.recents, derniers.take(RECENTS).depuis(virage.positions.replayCache.lastOrNull()), retirables = true)
  }

  private fun remplir(liste: Int, lieux: List<Lieu>, icone: Int? = null, retirables: Boolean) = findViewById<LinearLayout>(liste).run {
    removeAllViews()
    lieux.forEach { lieu ->
      val ligne = layoutInflater.inflate(R.layout.lieu, this, false)
      ligne.findViewById<ImageView>(R.id.image).setImageResource(icone ?: lieu.sorte.icone)
      ligne.findViewById<TextView>(R.id.nom).text = lieu.nom
      ligne.findViewById<TextView>(R.id.precision).apply {
        text = lieu.detail
        isVisible = lieu.detail.isNotEmpty()
      }
      ligne.findViewById<TextView>(R.id.valeur).apply {
        text = lieu.valeur
        isVisible = lieu.valeur.isNotEmpty()
      }
      ligne.findViewById<TextView>(R.id.eloignement).text = lieu.distanceM?.let(::texteDistance)
      ligne.setOnClickListener {
        val ajout = (depart.etat.value as? Etat.Recherche)?.pour != null
        depart.toucher(lieu)
        if (ajout && ajoutDesParametres) ouvrirParametres()
      }
      if (retirables) ligne.setOnLongClickListener { vue -> proposer(vue, R.string.oublier_lieu) { depart.oublier(lieu) } }
      addView(ligne)
    }
  }

  private fun afficherAccueil(actif: Boolean, enRoute: EnRoute?) {
    carte.tracer(listOfNotNull(enRoute?.trajet))
    carte.arriver(enRoute?.arrivee)
    carte.guider(enRoute != null)
    findViewById<View>(R.id.attente).isVisible = false
    findViewById<View>(R.id.trajets).isVisible = false
    val repos = autorisee && !actif && enRoute == null
    findViewById<View>(R.id.entete).isVisible = !repos
    findViewById<View>(R.id.accueil).isVisible = autorisee && enRoute == null
    listOf(R.id.lieux_accueil, R.id.raccourcis, R.id.libre).forEach { findViewById<View>(it).isVisible = repos }
    val (titre, detail) = when {
      positionApproximative() -> getString(R.string.position_approximative) to getString(R.string.position_approximative_detail)
      !autorisee -> getString(R.string.position_coupee) to getString(R.string.position_coupee_detail)
      enRoute?.trajet != null -> getString(R.string.vers, enRoute.arrivee.nom) to enRoute.trajet.run { "${texteDuree(totalS)}, ${texteDistance(distanceM)}" }
      else -> getString(R.string.trajet) to getString(R.string.en_route_detail)
    }
    ecrire(titre, detail)
    findViewById<Button>(R.id.refus).run {
      isVisible = !autorisee
      setText(if (positionApproximative()) R.string.position_exacte else R.string.position_autoriser)
    }
    bouton(R.string.arreter, actif, arret = true)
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
    findViewById<View>(R.id.accueil).isVisible = false
    findViewById<View>(R.id.entete).isVisible = true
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
