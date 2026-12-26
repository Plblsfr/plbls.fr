package fr.plbls.virage

import android.Manifest
import android.animation.ValueAnimator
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
import android.text.SpannableString
import android.text.Spanned
import android.text.method.LinkMovementMethod
import android.text.style.RelativeSizeSpan
import android.transition.AutoTransition
import android.transition.TransitionManager
import android.transition.TransitionSet
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityManager.FLAG_CONTENT_CONTROLS
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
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
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat
import androidx.core.view.children
import androidx.core.view.doOnNextLayout
import androidx.core.view.doOnPreDraw
import androidx.core.view.isGone
import androidx.core.view.isInvisible
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import androidx.core.view.setPadding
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
private const val RECENTS = 2
private const val REPLI_MS = 10_000
private const val DOUBLE_APPUI_MS = 800L
private const val GRAND_TEXTE = 1.15f
private const val ATTENTE_TRACE_MS = 380L
private const val DISTANCE_SP = 42f
private const val PHRASE_SP = 28f
private const val UNITE_SP = 20f
private const val SURLIGNE = 10_000
private val BANDES = listOf(R.id.alerte, R.id.perdu, R.id.offre, R.id.ensuite)
private val LETTRES = Regex("[^\\d,]+")

class EcranTelephone : Ecran() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false
  private var positionPlusTard = false
  private var refusDefinitif = false
  private var ajoutDesParametres = false
  private var reprise: EnRoute? = null
  private var stationsVues = false
  private var bords = Insets.NONE
  private var deplie = false
  private val replier = Runnable { deplier(false) }
  private var cote: Int? = null
  private var auClavier = false
  private var serre = false
  private var page: Any? = null
  private var bande: Int? = null
  private var consigne: List<Any?> = emptyList()
  private val enConduite get() = ServiceTrajet.enCours.value
  private val informe get() = enConduite || depart.etat.value == Etat.Accueil
  private val cadrans get() = listOf(R.id.cadran, R.id.cadran_haut).map { findViewById<Cadran>(it) }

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
    empilerLesRaccourcis()
    ecouterLesBoutons()
    ecouterLaRecherche()
    autorisee = positionAutorisee()
    afficherAcces(virage.accessible())
    if (savedInstanceState == null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) intent.data?.let(::recevoir)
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
        launch {
          virage.atteinte.collect {
            if (depart.etat.value is Etat.Choix) return@collect
            carte.arriver(virage.drapeau)
            ecrireAccueil()
          }
        }
        launch { virage.vitesse.collect(::afficherLimite) }
        launch { virage.proche.collect { afficherAlerte() } }
        launch { virage.proposition.collectLatest(::proposer) }
        launch { virage.bulletin.collect { afficherAlertes() } }
        launch { virage.carnet.derniers.collect { afficherRecents() } }
        launch { virage.voix.muette.collect(::afficherSon) }
        launch { virage.voix.absente.collect { if (it) Toast.makeText(this@EcranTelephone, R.string.voix_absente, Toast.LENGTH_LONG).show() } }
        if (autorisee) {
          var situee = false
          virage.positions.collect {
            carte.placer(virage.surLaRoute(it))
            if (!situee) afficherRecents()
            situee = true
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
    intent.data?.let(::recevoir)
  }

  private fun recevoir(adresse: Uri) {
    if (!demandeDeTrajet(adresse.toString())) return depart.connecter(adresse)
    val recue = lireDemande(adresse.toString())
    if (recue == null) Toast.makeText(this, R.string.lieu_illisible, Toast.LENGTH_LONG).show() else depart.ouvrir(recue)
    if (recue is Demande.Texte) findViewById<EditText>(R.id.recherche).setText(recue.texte)
  }

  private fun poserLesMarges() {
    val racine = findViewById<FrameLayout>(R.id.racine)
    val bas = findViewById<View>(R.id.bas)
    val panneau = findViewById<View>(R.id.panneau)
    val ouvert = findViewById<View>(R.id.ouvert)
    val arrivee = findViewById<View>(R.id.arrivee)
    val voile = findViewById<View>(R.id.voile)
    val resultats = findViewById<View>(R.id.resultats).apply { clipToOutline = true }
    val acces = findViewById<View>(R.id.acces)
    val hauteurBarre = resources.getDimensionPixelSize(R.dimen.hauteur_barre)
    val basPanneau = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    val tete = findViewById<View>(R.id.tete)
    val consigne = findViewById<View>(R.id.consigne).apply { clipToOutline = true }
    val feuille = findViewById<View>(R.id.feuille)
    val vide = findViewById<View>(R.id.vide)
    val colonne = if (enPaysage()) mettreEnColonne(racine, tete, listOf(panneau, ouvert, arrivee)) else null
    var haut = 0
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val clavier = marges.getInsets(WindowInsetsCompat.Type.ime())
      bords = barres
      auClavier = clavier.bottom > barres.bottom
      serre = auClavier && racine.height - barres.top - clavier.bottom < resources.getDimensionPixelSize(R.dimen.place_saisie)
      acces.updatePadding(top = barres.top, bottom = barres.bottom)
      voile.updateLayoutParams { height = barres.top + basPanneau }
      if (colonne != null) {
        val largeur = barres.left + resources.getDimensionPixelSize(R.dimen.colonne)
        cote = largeur
        colonne.updateLayoutParams { width = largeur }
        colonne.updatePadding(left = barres.left, top = barres.top)
        panneau.updatePadding(bottom = basPanneau + barres.bottom)
        listOf(ouvert, arrivee).forEach { it.translationY = -barres.bottom.toFloat() }
        bas.updateLayoutParams<ViewGroup.MarginLayoutParams> { marginStart = largeur }
        findViewById<View>(R.id.retour).run {
          translationX = largeur.toFloat()
          translationY = barres.top.toFloat()
        }
        findViewById<View>(R.id.parametres).run {
          translationX = -barres.right.toFloat()
          translationY = barres.top.toFloat()
        }
        bas.updatePadding(right = barres.right, bottom = maxOf(barres.bottom, clavier.bottom))
        resultats.updatePadding(top = barres.top, right = barres.right + basPanneau, bottom = maxOf(barres.bottom, clavier.bottom))
        ouvrirLaFeuille()
        return@setOnApplyWindowInsetsListener marges
      }
      haut = barres.top + hauteurBarre
      tete.updatePadding(top = barres.top)
      findViewById<View>(R.id.parametres).translationY = barres.top.toFloat()
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      poserLeBas()
      resultats.updatePadding(bottom = maxOf(barres.bottom, clavier.bottom))
      ouvrirLaFeuille()
      marges
    }
    panneau.addOnLayoutChangeListener { _, _, dessus, _, dessous, _, ancienDessus, _, ancienDessous ->
      val gain = dessous - dessus - (ancienDessous - ancienDessus)
      if (gain > 0 && ancienDessous > ancienDessus) panneau.entrer(panneau.translationY + gain, 1f)
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val plancher = when {
        vide.isVisible -> feuille.top
        arrivee.isVisible -> arrivee.hautDans(racine) - basPanneau
        else -> (if (ouvert.isVisible) ouvert else panneau).hautDans(racine)
      }
      val zone = if (colonne == null) Rect(0, if (consigne.isVisible) consigne.bottom else haut, racine.width, plancher)
      else Rect(colonne.width, bords.top, racine.width - bords.right, racine.height - bords.bottom)
      carte.marges(zone, racine.width, racine.height)
    }
  }

  private fun enPaysage() = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE

  private fun View.hautDans(racine: ViewGroup) = Rect().also { racine.offsetDescendantRectToMyCoords(this, it) }.top

  private fun poserLeBas() {
    val bas = findViewById<View>(R.id.bas)
    val panneau = findViewById<View>(R.id.panneau)
    if (panneau.parent === bas) bas.updatePadding(bottom = if (panneau.isGone) bords.bottom else 0)
  }

  private fun mettreEnColonne(racine: FrameLayout, tete: View, panneaux: List<View>) = LinearLayout(this).also { colonne ->
    val (resultats, retour) = listOf(R.id.resultats, R.id.retour).map { findViewById<View>(it) }
    (panneaux + listOf(tete, resultats, retour)).forEach { (it.parent as ViewGroup).removeView(it) }
    resultats.setBackgroundResource(R.color.papier)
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
    colonne.clipChildren = false
    colonne.addView(tete, LinearLayout.LayoutParams(-1, -2))
    colonne.addView(defile, LinearLayout.LayoutParams(-1, 0, 1f))
    val dessus = racine.indexOfChild(findViewById(R.id.bas)) + 1
    racine.addView(colonne, dessus, FrameLayout.LayoutParams(-2, -1))
    racine.addView(retour, dessus)
    racine.addView(resultats, dessus, FrameLayout.LayoutParams(-1, -1))
  }

  private fun empilerLesRaccourcis() {
    if (resources.configuration.fontScale <= GRAND_TEXTE) return
    findViewById<LinearLayout>(R.id.raccourcis).run {
      orientation = LinearLayout.VERTICAL
      children.forEach { it.updateLayoutParams<LinearLayout.LayoutParams> {
        width = ViewGroup.LayoutParams.MATCH_PARENT
        weight = 0f
        marginEnd = 0
      } }
      children.last().updateLayoutParams<ViewGroup.MarginLayoutParams> { topMargin = resources.getDimensionPixelSize(R.dimen.marge_barre) }
    }
  }

  private fun ouvrirLaFeuille() {
    val etat = depart.etat.value
    val recherche = etat is Etat.Recherche || etat is Etat.Proches
    val partagee = recherche && (enConduite || (etat as? Etat.Proches)?.genre == Genre.CARBURANT)
    afficherAlerte()
    afficherOffre()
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

  private fun poserLesRaccourcis() = listOf(R.id.raccourcis_accueil, R.id.raccourcis_recherche).forEach { grille ->
    findViewById<GridLayout>(grille).run {
      if (resources.configuration.fontScale > GRAND_TEXTE || enPaysage() && grille == R.id.raccourcis_accueil) columnCount = 2
      Repere.entries.forEach { repere ->
        val raccourci = raccourci(this, if (repere == Repere.FAVORI) repere.liste else repere.nom, repere.icone) { ouvrir(repere) }
        raccourci.setOnLongClickListener { proposer(it, R.string.modifier, ::ouvrirParametres) }
      }
      Genre.entries.forEach { genre -> raccourci(this, genre.titre, genre.sorte.icone) { depart.montrer(genre, surTrajet = genre == Genre.CARBURANT && virage.guidage.value != null) } }
    }
  }

  private fun raccourci(grille: GridLayout, nom: Int, icone: Int, toucher: () -> Unit): View =
    layoutInflater.inflate(R.layout.raccourci, grille, false).apply {
      findViewById<ImageView>(R.id.raccourci_image).setImageResource(icone)
      findViewById<TextView>(R.id.raccourci_nom).setText(nom)
      setOnClickListener {
        fermerLaSaisie()
        toucher()
      }
      grille.addView(this)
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
    PopupMenu(this, vue).run {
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
    listOf(Triple(R.id.arrivee, R.string.voir_trajet, true), Triple(R.id.replier, R.string.replier_trajet, false)).forEach { (vue, action, oui) ->
      findViewById<View>(vue).run {
        setOnClickListener { deplier(oui) }
        ViewCompat.replaceAccessibilityAction(this, AccessibilityActionCompat.ACTION_CLICK, getString(action), null)
      }
    }
    listOf(R.id.chercher, R.id.aller).forEach { bouton ->
      findViewById<View>(bouton).setOnClickListener {
        deplier(false)
        depart.chercher("", carte.derniere)
        if ((carte.derniere?.speed ?: 0f) < ARRET_VITESSE) ouvrirClavier()
      }
    }
    findViewById<View>(R.id.libre).setOnClickListener {
      virage.atteinte.value = null
      ServiceTrajet.demarrer(this)
      demanderNotifications()
    }
    listOf(R.id.arreter, R.id.arreter_trajet).forEach { bouton -> findViewById<View>(bouton).setOnClickListener { virage.arreterLeTrajet() } }
    findViewById<View>(R.id.garer).setOnClickListener { depart.montrer(Genre.PARKING) }
    findViewById<View>(R.id.reprendre).setOnClickListener { reprise?.let(depart::reprendre) }
    findViewById<View>(R.id.etape).setOnClickListener { retirerEtape() }
    findViewById<View>(R.id.stations).setOnClickListener {
      deplier(false)
      depart.montrer(Genre.CARBURANT, surTrajet = true)
    }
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
      val choix = depart.etat.value as? Etat.Choix ?: return@setOnClickListener
      when {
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
    retourSysteme = onBackPressedDispatcher.addCallback(this, false) { if (deplie) deplier(false) else quitter() }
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
    retourSysteme.isEnabled = etat != Etat.Accueil || deplie
    if (etat !is Etat.Recherche) fermerLaSaisie()
    ouvrirLaFeuille()
    reduireLaConsigne(etat != Etat.Accueil)
    listOf(R.id.resultats, R.id.barre).forEach { findViewById<View>(it).isVisible = recherche }
    findViewById<View>(R.id.favori).isVisible = choix != null
    findViewById<View>(R.id.arreter).isVisible = actif && choix == null
    findViewById<View>(R.id.retour).isVisible = choix != null
    afficherRecentrer()
    findViewById<View>(R.id.effacer).isVisible = findViewById<EditText>(R.id.recherche).text.isNotEmpty()
    if (etat is Etat.Recherche) afficherLieux(etat.lieux, etat.message, etat.liste?.icone, retirables = etat.derniers && etat.pour == null)
    if (proches != null) afficherLieux(proches.lieux, proches.message)
    afficherFiltre(etat)
    if (choix != null) afficherChoix(choix) else afficherAccueil(actif, enRoute)
    afficherReprise()
  }

  private fun afficherRecentrer() {
    findViewById<View>(R.id.recentrer).isVisible = carte.ecartee.value && (depart.etat.value as? Etat.Choix)?.trajets.isNullOrEmpty()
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
    val marge = resources.getDimensionPixelSize(R.dimen.marge_consigne) / if (reduite) 2 else 1
    findViewById<View>(R.id.manoeuvre).updatePadding(top = marge, bottom = marge)
    findViewById<TextView>(R.id.rue).maxLines = if (reduite) 1 else 2
  }

  private fun afficherReprise() = findViewById<Button>(R.id.reprendre).run {
    val route = reprise
    isVisible = route != null && autorisee && depart.etat.value == Etat.Accueil
    if (route != null) text = getString(R.string.reprendre_vers, route.arrivee.nom)
    afficherRecents()
  }

  private fun afficherGuidage(guidage: Guidage?) {
    val etat = depart.etat.value
    val visible = guidage != null && etat == Etat.Accueil
    if (!visible) deplier(false)
    listOf(R.id.son, R.id.voies).forEach { findViewById<View>(it).isVisible = visible }
    findViewById<View>(R.id.manoeuvre).isVisible = guidage != null
    findViewById<View>(R.id.panneau).run {
      isInvisible = !enConduite && (etat is Etat.Recherche || etat is Etat.Proches)
      if (visible) isVisible = false
      val marge = resources.getDimensionPixelSize(if (etat is Etat.Choix) R.dimen.marge_signe else R.dimen.marge_panneau)
      updatePadding(left = marge, right = marge)
    }
    findViewById<View>(R.id.arrivee).isVisible = visible && !deplie
    findViewById<View>(R.id.ouvert).isVisible = visible && deplie
    poserLeBas()
    findViewById<View>(R.id.parametres).isVisible = !visible && etat == Etat.Accueil
    afficherAlerte()
    afficherOffre()
    changerDePage(etat, guidage != null)
    if (guidage != null && !virage.enVoiture) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    ecrireAccueil()
    if (guidage == null) return
    dessinerConsigne(guidage, reduite = etat != Etat.Accueil)
    findViewById<ImageView>(R.id.signe).run {
      rotation = guidage.versLaRoute?.takeIf { guidage.horsRoute }?.toFloat() ?: 0f
      if (guidage.suit) annoncer(guidage.prochaine, guidage.prochaine.texte) else titreConsigne(guidage).let { annoncer(it, it) }
    }
    findViewById<TextView>(R.id.dans).run {
      ecrireDistance(titreConsigne(guidage), reduite = etat != Etat.Accueil)
      setTextColor(getColor(if (virage.gpsPerdu.value) R.color.gris else R.color.encre))
    }
    findViewById<TextView>(R.id.rue).text = texteConsigne(guidage)
    findViewById<ImageView>(R.id.voies).run {
      val voies = guidage.voies
      isVisible = visible && voies.isNotEmpty()
      setImageBitmap(if (voies.isEmpty()) null else dessinerVoies(voies))
      contentDescription = if (voies.isEmpty()) null else texteVoies(voies)
    }
    guidage.suivante?.let { findViewById<TextView>(R.id.rue_ensuite).text = texteManoeuvre(it) }
    afficherArrivee(guidage)
  }

  private fun dessinerConsigne(guidage: Guidage, reduite: Boolean) {
    val perdu = guidage.horsRoute && guidage.versLaRoute == null
    val nouvelle = listOf(if (guidage.suit) guidage.prochaine else titreConsigne(guidage), guidage.suivante, perdu, reduite)
    val ancienne = consigne
    if (nouvelle == ancienne) return
    consigne = nouvelle
    if (ancienne.isNotEmpty() && nouvelle.first() != ancienne.first()) {
      findViewById<View>(R.id.manoeuvre).entrer(resources.getDimension(R.dimen.glissement_court))
    }
    findViewById<ImageView>(R.id.signe).run {
      when {
        !guidage.horsRoute -> setImageIcon(image(guidage.prochaine).toIcon(context))
        perdu -> setImageResource(R.drawable.ic_trajet)
        else -> setImageResource(R.drawable.ic_tout_droit)
      }
      translationX = if (guidage.horsRoute) 0f else -drawable.retrait(layoutParams.width).toFloat()
    }
    guidage.suivante?.let { suivante ->
      findViewById<ImageView>(R.id.signe_ensuite).run {
        setImageIcon(image(suivante).toIcon(context))
        translationX = -drawable.retrait(layoutParams.width).toFloat()
      }
    }
  }

  private fun TextView.ecrireDistance(titre: String, reduite: Boolean) {
    val taille = if (titre.first().isDigit() && !reduite) DISTANCE_SP else PHRASE_SP
    textSize = taille
    text = SpannableString(titre).apply {
      if (titre.any(Char::isDigit)) LETTRES.findAll(titre).forEach { setSpan(RelativeSizeSpan(UNITE_SP / taille), it.range.first, it.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) }
    }
  }

  private fun changerDePage(etat: Etat, enGuidage: Boolean) {
    val feuille = when {
      cote != null -> R.id.resultats
      enConduite || (etat as? Etat.Proches)?.genre == Genre.CARBURANT -> R.id.feuille
      else -> R.id.tete
    }
    val (nouvelle, vue) = when {
      etat is Etat.Recherche || etat is Etat.Proches -> Etat.Recherche::class to feuille
      etat is Etat.Choix -> Etat.Choix::class to R.id.panneau
      enGuidage -> Guidage::class to R.id.cote
      else -> Etat.Accueil::class to R.id.panneau
    }
    val ancienne = page
    page = nouvelle
    if (ancienne == null || ancienne == nouvelle) return
    val racine = findViewById<ViewGroup>(R.id.racine)
    findViewById<View>(vue).run {
      if (nouvelle == Etat.Recherche::class) entrer(resources.getDimension(R.dimen.glissement))
      else doOnPreDraw { entrer((racine.height - hautDans(racine)).toFloat(), 1f) }
    }
  }

  private fun ecrireAccueil() {
    val etat = depart.etat.value
    if (etat is Etat.Choix) return
    val guidage = virage.guidage.value
    val route = virage.enRoute.value
    val atteinte = virage.atteinte.value.takeIf { autorisee && guidage == null }
    val repos = autorisee && !enConduite && route == null
    findViewById<View>(R.id.entete).isVisible = !repos || atteinte != null
    findViewById<View>(R.id.loup_arrivee).isVisible = atteinte != null
    listOf(R.id.loup, R.id.lieux_accueil).forEach { findViewById<View>(it).isVisible = repos && atteinte == null }
    val (titre, detail) = when {
      positionApproximative() -> getString(R.string.position_approximative) to getString(R.string.position_approximative_detail)
      !autorisee -> getString(R.string.position_coupee) to getString(R.string.position_coupee_detail)
      guidage != null -> texteHeure(guidage.heure) to listOfNotNull(texteReste(guidage), texteRetard()).joinToString()
      route?.trajet != null -> getString(R.string.vers, route.arrivee.nom) to route.trajet.run { "${texteDuree(totalS)}, ${texteDistance(distanceM)}" }
      atteinte != null -> getString(R.string.arrive) to atteinte.nom
      else -> getString(R.string.trajet) to getString(R.string.en_route_detail)
    }
    ecrire(titre, detail)
    findViewById<View>(R.id.garer).isVisible = atteinte != null
  }

  private fun texteRetard() = virage.circulation.retardS.value.takeIf { it >= 60 }?.let { getString(R.string.retard_trafic, texteDuree(it)) }

  private fun afficherArrivee(guidage: Guidage) {
    listOf(R.id.heure, R.id.heure_ouverte).forEach { findViewById<TextView>(it).text = texteHeure(guidage.heure) }
    listOf(R.id.reste, R.id.reste_ouvert).forEach { findViewById<TextView>(it).text = texteReste(guidage) }
    findViewById<TextView>(R.id.retard).run {
      text = texteRetard()
      isVisible = text.isNotEmpty()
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
    TransitionManager.beginDelayedTransition(ouvert.parent as ViewGroup, AutoTransition().setOrdering(TransitionSet.ORDERING_TOGETHER).setDuration(PANNEAU_MS).setInterpolator(POSER))
    ouvert.removeCallbacks(replier)
    findViewById<View>(R.id.arreter_trajet).run {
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
    val guidage = virage.guidage.value
    val voulue = when {
      !informe || serre -> null
      virage.proche.value?.zone == false -> R.id.alerte
      guidage != null && virage.gpsPerdu.value -> R.id.perdu
      virage.proposition.value != null -> R.id.offre
      depart.etat.value == Etat.Accueil && guidage?.suit == true && guidage.suivante != null -> R.id.ensuite
      else -> null
    }
    changerDeBande(voulue)
    findViewById<View>(R.id.consigne).run {
      val visible = guidage != null || voulue != null
      if (visible && !isVisible) doOnPreDraw { entrer(-bottom.toFloat(), 1f) }
      isVisible = visible
    }
    cadrans.forEach { it.direGpsPerdu = voulue != R.id.perdu }
  }

  private fun changerDeBande(voulue: Int?) {
    val ancienne = bande
    if (voulue == ancienne) return
    bande = voulue
    val dessous = ancienne.takeIf { voulue != null && it != R.id.offre && findViewById<View>(R.id.consigne).isVisible }
    val vues = BANDES.map { findViewById<View>(it) }
    vues.forEach { it.isVisible = it.id == voulue || it.id == dessous }
    vues.find { it.id == voulue }?.run {
      bringToFront()
      recouvrir { vues.filter { it.id != bande }.forEach { it.isVisible = false } }
    }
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
      annoncer(proche.alerte.id, proche.alerte.titre)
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
    val offre = virage.proposition.value ?: return
    findViewById<TextView>(R.id.offre_arrivee).text = arriveeOffre(offre)
    findViewById<TextView>(R.id.offre_gain).text = texteOffre(offre)
    findViewById<View>(R.id.prendre).annoncer(offre, listOf(getString(R.string.prendre), arriveeOffre(offre), texteOffre(offre)).joinToString(", "))
  }

  private suspend fun proposer(offre: Proposition?) {
    afficherOffre()
    if (depart.etat.value !is Etat.Choix) dessinerLaCarte()
    if (offre == null) return carte.comparer(null)
    if (depart.etat.value == Etat.Accueil && findViewById<View>(R.id.offre).isVisible) findViewById<View>(R.id.racine).doOnNextLayout { it.post { carte.comparer(offre) } }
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
      isVisible = derniers && ouverture && !enConduite
      setText(if (annulable) R.string.annuler else R.string.oublier)
    }
    findViewById<View>(R.id.raccourcis_recherche).isVisible = ouverture || recherche?.panne != null && recherche.pour == null
    findViewById<View>(R.id.sources).isVisible = ouverture && !enConduite
    findViewById<View>(R.id.lignes_attente).isVisible = recherche?.attente == true
    afficherPanne(recherche?.panne)
    findViewById<View>(R.id.filtre).isVisible = proches?.genre == Genre.CARBURANT
    if (proches?.genre != Genre.CARBURANT) return
    findViewById<LinearLayout>(R.id.essences).puces(Essence.entries, proches.essence, Essence::nom) { depart.montrer(Genre.CARBURANT, it, proches.surTrajet) }
  }

  private fun afficherPanne(panne: Echec?) {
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
    cadrans.forEach { it.montrer(position, virage.vitesse.value) }
    afficherCadran()
  }

  private fun afficherCadran() {
    val visible = informe && carte.derniere != null && virage.cadranVisible()
    cadrans.forEach { it.isVisible = visible }
    findViewById<View>(R.id.cote).updatePadding(left = if (visible) resources.getDimensionPixelSize(R.dimen.place_cadran) else 0)
  }

  private fun afficherFavori(arrivee: Lieu) = findViewById<ImageButton>(R.id.favori).run {
    val garde = virage.carnet.favori(arrivee)
    setImageResource(if (garde) R.drawable.ic_favori_plein else R.drawable.ic_favori)
    contentDescription = getString(if (garde) R.string.retirer_favori else R.string.garder_favori)
  }

  private fun montrerSources() {
    val texte = AlertDialog.Builder(this).setTitle(R.string.sources).setMessage(getText(R.string.sources_detail))
      .setPositiveButton(R.string.fermer, null).ouvrir().findViewById<TextView>(android.R.id.message)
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
    val derniers = virage.carnet.derniers.value.filterNot { reprise?.arrivee?.memeEndroit(it) == true }
    findViewById<View>(R.id.astuce).isVisible = derniers.isEmpty()
    remplir(R.id.recents, derniers.take(RECENTS).depuis(carte.derniere), retirables = true)
  }

  private fun remplir(liste: Int, lieux: List<Lieu>, icone: Int? = null, retirables: Boolean) = findViewById<LinearLayout>(liste).run {
    removeAllViews()
    lieux.forEach { lieu ->
      val ligne = layoutInflater.inflate(R.layout.lieu, this, false)
      ligne.findViewById<ImageView>(R.id.image).setImageResource(icone ?: lieu.sorte.icone)
      ligne.findViewById<TextView>(R.id.nom).text = lieu.nom
      ligne.findViewById<TextView>(R.id.precision).apply {
        text = listOf(lieu.detail, lieu.note).filter(String::isNotEmpty).joinToString("\n")
        isVisible = text.isNotEmpty()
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
    dessinerLaCarte()
    carte.arriver(virage.drapeau)
    carte.guider(enRoute != null)
    findViewById<View>(R.id.attente).isVisible = false
    findViewById<View>(R.id.trajets).isVisible = false
    findViewById<View>(R.id.accueil).isVisible = autorisee && enRoute == null
    listOf(R.id.raccourcis_accueil, R.id.libre).forEach { findViewById<View>(it).isVisible = !actif }
    findViewById<Button>(R.id.refus).run {
      isVisible = !autorisee
      setText(if (positionApproximative()) R.string.position_exacte else R.string.position_autoriser)
    }
    findViewById<View>(R.id.trajet).isVisible = false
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
    listOf(R.id.refus, R.id.garer, R.id.accueil).forEach { findViewById<View>(it).isVisible = false }
    findViewById<View>(R.id.entete).isVisible = true
    findViewById<View>(R.id.loup_arrivee).isVisible = false
    findViewById<View>(R.id.attente).isVisible = calcul
    bouton(
      when {
        choix.connexion -> R.string.se_connecter
        choix.message != null -> R.string.reessayer
        else -> R.string.partir
      },
      !calcul,
    )
    val retard = afficherTrajets(choix)
    carte.etiqueter(etiqueter(choix.trajets, choix.choisi))
    if (choix.trajets.isEmpty() && virage.guidage.value != null) return
    carte.guider(false)
    val vise = carte.viser(choix.arrivee)
    val nouveaux = carte.tracer(choix.trajets, choix.choisi, retard)
    if (vise || nouveaux && choix.trajets.isNotEmpty()) findViewById<View>(R.id.racine).doOnNextLayout { it.post { carte.cadrer() } }
  }

  private fun afficherTrajets(choix: Etat.Choix): Long = findViewById<LinearLayout>(R.id.trajets).run {
    isVisible = choix.trajets.isNotEmpty()
    val nouveaux = tag != choix.trajets
    if (nouveaux) {
      tag = choix.trajets
      removeAllViews()
      choix.trajets.indices.forEach { indice ->
        layoutInflater.inflate(R.layout.trajet, this)
        getChildAt(indice).setOnClickListener { depart.choisir(indice) }
      }
    }
    val retard = if (nouveaux) ATTENTE_TRACE_MS else 0
    children.zip(choix.trajets.asSequence()).forEachIndexed { indice, (ligne, trajet) ->
      ecrireTrajet(ligne, trajet)
      surligner(ligne, indice == choix.choisi, retard)
    }
    retard
  }

  private fun ecrireTrajet(ligne: View, trajet: Trajet) = listOf(
    R.id.duree to texteDuree(trajet.totalS),
    R.id.total to totalTrajet(trajet),
    R.id.genre to getString(titreTrajet(trajet)),
    R.id.distance to texteDistance(trajet.distanceM),
    R.id.couts to (listOf(arriveeTrajet(trajet)) + coutsTrajet(trajet)).joinToString("\n"),
  ).forEach { (vue, texte) -> ligne.findViewById<TextView>(vue).text = texte }

  private fun surligner(ligne: View, choisi: Boolean, retard: Long) {
    if (ligne.isSelected == choisi) return
    ligne.isSelected = choisi
    ligne.findViewById<View>(R.id.trace_choisie).animate().alpha(if (choisi) 1f else 0f).setDuration(COULEUR_MS).setInterpolator(POSER).setStartDelay(retard)
    val trait = ligne.findViewById<View>(R.id.duree).background
    (ligne.tag as? ValueAnimator)?.cancel()
    ligne.tag = if (choisi) {
      trait.alpha = OPAQUE
      animer(TRACE_MS, TRACER, retard) { trait.level = (it * SURLIGNE).toInt() }
    } else {
      animer(COULEUR_MS, POSER) { trait.alpha = ((1 - it) * OPAQUE).toInt() }
    }
  }

  private fun ecrire(titre: String, detail: String) {
    findViewById<TextView>(R.id.titre).text = titre
    findViewById<TextView>(R.id.detail).text = detail
  }

  private fun bouton(texte: Int, visible: Boolean) = findViewById<Button>(R.id.trajet).run {
    isVisible = visible
    setText(texte)
  }
}

fun View.annoncer(cle: Any, texte: String) {
  android.util.Log.i("ESSAI", "annoncer $texte shown=$isShown memecle=${tag == cle} a11y=${context.getSystemService(android.view.accessibility.AccessibilityManager::class.java).isEnabled} parents=${generateSequence(this) { it.parent as? View }.map { it.visibility }.toList()}")
  if (tag == cle || !isShown) return
  tag = cle
  if (contentDescription == texte) sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED) else contentDescription = texte
}
