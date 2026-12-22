package fr.plbls.virage

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Rect
import android.location.Location
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.RelativeSizeSpan
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.viewModels
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.doOnNextLayout
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

class EcranTelephone : ComponentActivity() {
  private lateinit var carte: Carte
  private val depart: Depart by viewModels()
  private lateinit var retourSysteme: OnBackPressedCallback
  private var autorisee = false

  private val demande = registerForActivityResult(RequestMultiplePermissions()) {}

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
    if (savedInstanceState == null) {
      demande.launch(
        listOfNotNull(
          Manifest.permission.ACCESS_FINE_LOCATION,
          Manifest.permission.ACCESS_COARSE_LOCATION,
          Manifest.permission.POST_NOTIFICATIONS.takeIf { Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU },
        ).toTypedArray(),
      )
      intent?.data?.let { depart.connecter(it, carte.derniere) }
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.RESUMED) {
        autorisee = positionAutorisee()
        launch {
          combine(depart.etat, ServiceTrajet.enCours, virage.enRoute, ::Triple).collect { (etat, actif, enRoute) ->
            afficher(etat, actif, enRoute)
            afficherGuidage(virage.guidage.value)
          }
        }
        launch { virage.guidage.collect(::afficherGuidage) }
        launch { virage.voix.muette.collect(::afficherSon) }
        launch { virage.voix.absente.collect { if (it) Toast.makeText(this@EcranTelephone, R.string.voix_absente, Toast.LENGTH_LONG).show() } }
        if (autorisee) {
          virage.positions.collect {
            carte.placer(it)
            afficherVitesse(it)
          }
        }
      }
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    intent.data?.let { depart.connecter(it, carte.derniere) }
  }

  private fun poserLesMarges() {
    val racine = findViewById<FrameLayout>(R.id.racine)
    val bas = findViewById<View>(R.id.bas)
    val panneau = findViewById<View>(R.id.panneau)
    val resultats = findViewById<View>(R.id.resultats)
    val hauteurBarre = resources.getDimensionPixelSize(R.dimen.hauteur_barre)
    val basPanneau = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    val consigne = findViewById<View>(R.id.consigne).apply { clipToOutline = true }
    val flottants = listOf(R.id.barre, R.id.retour, R.id.consigne).map { findViewById<View>(it) }
    var haut = 0
    ViewCompat.setOnApplyWindowInsetsListener(racine) { _, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val clavier = marges.getInsets(WindowInsetsCompat.Type.ime())
      haut = barres.top + hauteurBarre
      flottants.forEach { it.translationY = barres.top.toFloat() }
      panneau.updatePadding(bottom = basPanneau + barres.bottom)
      resultats.updatePadding(top = haut, bottom = maxOf(barres.bottom, clavier.bottom))
      marges
    }
    racine.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
      val plancher = bas.top + panneau.top
      val plafond = if (consigne.isVisible) consigne.y.toInt() + consigne.height else haut
      val sommet = if (consigne.isVisible) plafond + (plancher - plafond) / 2 else plafond
      carte.marges(Rect(0, sommet, racine.width, plancher), racine.width, racine.height)
    }
  }

  private fun ecouterLesBoutons() {
    findViewById<View>(R.id.recentrer).setOnClickListener { carte.recentrer() }
    findViewById<View>(R.id.son).setOnClickListener { virage.voix.basculer() }
    findViewById<View>(R.id.refus).setOnClickListener {
      startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
    }
    findViewById<View>(R.id.retour).setOnClickListener { quitter() }
    findViewById<View>(R.id.quitter).setOnClickListener { quitter() }
    findViewById<View>(R.id.trajet).setOnClickListener {
      val choix = depart.etat.value as? Etat.Choix
      when {
        choix == null -> if (ServiceTrajet.enCours.value) ServiceTrajet.arreter(this) else ServiceTrajet.demarrer(this)
        choix.connexion -> connecter()
        choix.trajets.isEmpty() -> depart.aller(choix.arrivee, carte.derniere)
        else -> partir(choix)
      }
    }
    retourSysteme = onBackPressedDispatcher.addCallback(this, false) { quitter() }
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
    virage.enRoute.value = EnRoute(choix.arrivee, choix.trajets[choix.choisi])
    ServiceTrajet.demarrer(this)
    depart.accueil()
    carte.recentrer()
  }

  private fun afficher(etat: Etat, actif: Boolean, enRoute: EnRoute?) {
    val recherche = etat is Etat.Recherche
    val choix = etat as? Etat.Choix
    retourSysteme.isEnabled = etat != Etat.Accueil
    listOf(R.id.resultats, R.id.quitter).forEach { findViewById<View>(it).isVisible = recherche }
    findViewById<View>(R.id.marque).isVisible = !recherche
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
    if (etat is Etat.Recherche) afficherLieux(etat)
    if (choix != null) afficherChoix(choix) else afficherAccueil(actif, enRoute)
  }

  private fun afficherGuidage(guidage: Guidage?) {
    val visible = guidage != null && depart.etat.value == Etat.Accueil
    listOf(R.id.consigne, R.id.vitesse, R.id.son).forEach { findViewById<View>(it).isVisible = visible }
    findViewById<View>(R.id.barre).isVisible = !visible && depart.etat.value !is Etat.Choix
    if (guidage != null) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    if (guidage == null || !visible) return
    findViewById<ImageView>(R.id.signe).setImageResource(
      if (guidage.horsRoute) R.drawable.ic_recentrer else signe(guidage.prochaine.type).icone,
    )
    findViewById<TextView>(R.id.dans).text = titreConsigne(guidage)
    findViewById<TextView>(R.id.rue).text = texteConsigne(guidage)
    val suivante = guidage.suivante.takeUnless { guidage.horsRoute || guidage.arrive }
    findViewById<View>(R.id.ensuite).isVisible = suivante != null
    suivante?.let {
      findViewById<ImageView>(R.id.signe_ensuite).setImageResource(signe(it.type).icone)
      findViewById<TextView>(R.id.rue_ensuite).text = it.nom
    }
    ecrire(texteHeure(guidage.heure), "${texteDuree(guidage.resteS)}, ${texteDistance(guidage.resteM)}")
  }

  private fun afficherSon(muette: Boolean) = findViewById<ImageButton>(R.id.son).run {
    setImageResource(if (muette) R.drawable.ic_muet else R.drawable.ic_son)
    contentDescription = getString(if (muette) R.string.remettre_voix else R.string.couper_voix)
  }

  private fun afficherVitesse(position: Location) {
    val unite = getString(R.string.kmh)
    findViewById<TextView>(R.id.vitesse).text = SpannableStringBuilder("${(position.speed * 3.6).roundToInt()}\n")
      .append(unite, RelativeSizeSpan(0.45f), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
  }

  private fun afficherLieux(etat: Etat.Recherche) {
    findViewById<TextView>(R.id.message).apply {
      isVisible = etat.message != null
      etat.message?.let(::setText)
    }
    findViewById<LinearLayout>(R.id.lieux).apply {
      removeAllViews()
      etat.lieux.forEach { lieu ->
        val ligne = layoutInflater.inflate(R.layout.lieu, this, false)
        ligne.findViewById<TextView>(R.id.nom).text = lieu.nom
        ligne.findViewById<TextView>(R.id.precision).text = lieu.detail
        ligne.setOnClickListener { depart.aller(lieu, carte.derniere) }
        addView(ligne)
      }
    }
  }

  private fun afficherAccueil(actif: Boolean, enRoute: EnRoute?) {
    carte.tracer(listOfNotNull(enRoute?.trajet))
    carte.guider(enRoute != null)
    findViewById<View>(R.id.attente).isVisible = false
    findViewById<View>(R.id.trajets).isVisible = false
    val (titre, detail) = when {
      !autorisee -> getString(R.string.position_coupee) to getString(R.string.position_coupee_detail)
      enRoute != null -> getString(R.string.vers, enRoute.arrivee.nom) to enRoute.trajet.run { "${texteDuree(dureeS)}, ${texteDistance(distanceM)}" }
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
      else -> R.string.un_trajet
    }
    ecrire(choix.arrivee.nom, getString(detail))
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
    val nouveaux = carte.tracer(choix.trajets, choix.choisi)
    if (nouveaux && choix.trajets.isNotEmpty()) findViewById<View>(R.id.racine).doOnNextLayout { it.post(carte::cadrer) }
  }

  private fun ligneTrajet(liste: ViewGroup, trajet: Trajet, indice: Int, choisi: Boolean) =
    layoutInflater.inflate(R.layout.trajet, liste, false).apply {
      val peage = when {
        trajet.peageCents == 0 -> getString(R.string.peage_aucun)
        trajet.peageEstime -> getString(R.string.peage_estime, textePrix(trajet.peageCents))
        else -> getString(R.string.peage, textePrix(trajet.peageCents))
      }
      findViewById<TextView>(R.id.genre).apply {
        setText(if (trajet.sansPeage) R.string.sans_peage else R.string.rapide)
        if (choisi) {
          setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_coche, 0, 0, 0)
          compoundDrawableTintList = getColorStateList(R.color.encre)
        }
      }
      findViewById<TextView>(R.id.couts).text = "$peage\n${getString(R.string.carburant, textePrix(trajet.carburantCents))}"
      findViewById<TextView>(R.id.duree).text = texteDuree(trajet.dureeS)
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
