package fr.plbls.virage

import android.app.AlertDialog
import android.content.Intent
import android.content.res.ColorStateList
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.method.DigitsKeyListener
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.TypefaceSpan
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.accessibility.AccessibilityManager
import android.widget.Button
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.core.widget.doAfterTextChanged
import androidx.lifecycle.lifecycleScope
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

const val AJOUTER = "ajouter"
private const val ANNULATION_MS = 8000
private const val PART_DETAIL = 15f / 17

class EcranParametres : Ecran() {
  private val choixImage = registerForActivityResult(PickVisualMedia()) { importer(it, Forme.IMAGE) }
  private val choixModele = registerForActivityResult(OpenDocument()) { importer(it, Forme.MODELE) }

  private var annulation: Job? = null

  private val choixJournal = registerForActivityResult(CreateDocument("text/plain"), ::enregistrerJournal)

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    window.isNavigationBarContrastEnforced = false
    setContentView(R.layout.parametres)
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(R.id.page)) { vue, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      vue.updatePadding(top = barres.top, bottom = barres.bottom)
      marges
    }
    findViewById<View>(R.id.retour).setOnClickListener { finish() }
    afficherFleche()
    afficherApparence()
    afficherEssences()
    afficherConsommation()
    afficherLieux()
    findViewById<View>(R.id.statistiques).ligne(R.drawable.ic_statistiques, getString(R.string.voir_statistiques), page = true) {
      startActivity(Intent(this, EcranStatistiques::class.java))
    }
    findViewById<View>(R.id.enregistrer_journal).ligne(R.drawable.ic_enregistrer, getString(R.string.journal_enregistrer)) {
      if (virage.journal.vide()) prevenir(R.string.journal_vide) else choixJournal.launch(getString(R.string.journal_fichier))
    }
    findViewById<View>(R.id.effacer_journal).ligne(R.drawable.ic_supprimer, getString(R.string.journal_effacer), couleur = R.color.danger) { effacerJournal() }
    findViewById<View>(R.id.compte).isVisible = virage.session.connecte.value
    findViewById<View>(R.id.deconnexion).ligne(R.drawable.ic_deconnexion, getString(R.string.se_deconnecter)) { deconnecter() }
  }

  private fun prevenir(texte: Int) = Toast.makeText(this, texte, Toast.LENGTH_LONG).show()

  private fun enregistrerJournal(adresse: Uri?) {
    if (adresse == null) return
    lifecycleScope.launch {
      val essai = tenter { contentResolver.openOutputStream(adresse, "wt")?.use(virage.journal::copier) ?: throw IOException("journal non enregistré") }
      prevenir(if (essai.raison == null) R.string.journal_enregistre else R.string.journal_echec)
    }
  }

  private fun effacerJournal() {
    AlertDialog.Builder(this).setTitle(R.string.journal_effacer_titre)
      .setPositiveButton(R.string.effacer) { _, _ ->
        virage.journal.effacer()
        prevenir(R.string.journal_efface)
      }
      .setNegativeButton(R.string.annuler, null)
      .ouvrir()
  }

  private fun deconnecter() {
    AlertDialog.Builder(this).setTitle(R.string.deconnexion_titre)
      .setMessage(if (virage.statistiques.accord) R.string.deconnexion_detail_stats else R.string.deconnexion_detail)
      .setPositiveButton(R.string.se_deconnecter) { _, _ ->
        virage.statistiques.accord = false
        virage.session.deconnecter(virage.portee)
        virage.arreterLeTrajet()
        finish()
      }
      .setNegativeButton(R.string.annuler, null)
      .ouvrir()
  }

  override fun onResume() {
    super.onResume()
    afficherReglages()
  }

  private fun afficherFleche() {
    val fleche = virage.reglages.fleche
    remplir(R.id.formes) {
      Forme.entries.forEach { forme ->
        val absente = when (forme) {
          Forme.IMAGE -> !virage.reglages.image.exists()
          Forme.MODELE -> !virage.reglages.modele.exists()
          else -> false
        }
        addView(
          case(R.layout.forme, forme.titre, forme == fleche.forme) {
            when {
              !absente && forme != fleche.forme -> changer(fleche.copy(forme = forme))
              forme == Forme.IMAGE -> choixImage.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
              forme == Forme.MODELE -> choixModele.launch(arrayOf("*/*"))
            }
          }.apply {
            if (isSelected) {
              foreground = context.getDrawable(R.drawable.ic_coche)
              foregroundTintList = getColorStateList(R.color.encre)
              foregroundGravity = Gravity.TOP or Gravity.END
            }
            if (absente) {
              setImageResource(R.drawable.ic_plus)
              imageTintList = getColorStateList(R.color.encre)
            } else {
              montrer(virage.reglages.fleche.copy(forme = forme, taille = Taille.PETITE, fichier = virage.reglages.fichier(forme)))
            }
          },
        )
      }
    }
    findViewById<ImageView>(R.id.apercu).montrer(fleche)
    findViewById<TextView>(R.id.forme).setText(
      when (fleche.forme) {
        Forme.IMAGE -> R.string.forme_image_detail
        Forme.MODELE -> R.string.forme_modele_detail
        else -> fleche.forme.titre
      },
    )
    findViewById<View>(R.id.tourner).run {
      isVisible = fleche.forme == Forme.MODELE
      ligne(R.drawable.ic_demi_tour, getString(R.string.tourner_modele)) { changer(fleche.copy(quarts = (fleche.quarts + 1) % 4)) }
    }
    findViewById<LinearLayout>(R.id.tailles).puces(Taille.entries, fleche.taille, { getString(it.titre) }) { changer(fleche.copy(taille = it)) }
    findViewById<LinearLayout>(R.id.contours).puces(Contour.entries, fleche.contour, { getString(it.titre) }) { changer(fleche.copy(contour = it)) }
    findViewById<View>(R.id.teintes).isVisible = !fleche.forme.importee
    remplir(R.id.teintes) {
      Teinte.entries.forEach { teinte ->
        addView(
          case(R.layout.teinte, teinte.titre, teinte == fleche.teinte) { changer(fleche.copy(teinte = teinte)) }.apply {
            backgroundTintList = ColorStateList.valueOf(teinte.couleur)
            setImageResource(if (isSelected) R.drawable.ic_coche else 0)
          },
        )
      }
    }
  }

  private fun LinearLayout.case(modele: Int, titre: Int, choisie: Boolean, faire: () -> Unit) =
    (layoutInflater.inflate(modele, this, false) as ImageButton).apply {
      contentDescription = getString(titre)
      isSelected = choisie
      if (modele == R.layout.forme) backgroundTintList = getColorStateList(if (choisie) R.color.choix else R.color.papier_3)
      setOnClickListener { faire() }
    }

  private fun changer(fleche: Fleche) {
    virage.reglages.fleche = fleche
    afficherFleche()
  }

  private fun ImageView.montrer(fleche: Fleche) {
    lifecycleScope.launch {
      setImageBitmap(withContext(Dispatchers.Default) { dessiner(fleche, APERCU_CAP, APERCU_INCLINAISON) })
    }
  }

  private fun importer(adresse: Uri?, forme: Forme) {
    if (adresse == null) return
    lifecycleScope.launch {
      if (tenter { virage.reglages.importer(adresse, forme) }.raison != null) {
        Toast.makeText(this@EcranParametres, if (forme == Forme.MODELE) R.string.modele_illisible else R.string.image_illisible, Toast.LENGTH_LONG).show()
      }
      afficherFleche()
    }
  }

  private fun afficherReglages() {
    afficherDiction()
    remplir(R.id.voix) { addView(interrupteur(Reglage.DIRE_EXCES)) }
    remplir(R.id.conduite) {
      CONDUITE.forEach { addView(interrupteur(it)) }
      addView(interrupteur(Reglage.MUSIQUE.titre, Reglage.MUSIQUE.detail, virage.musiqueVisible(), ::reglerMusique))
    }
    remplir(R.id.carte) { CARTE.forEach { addView(interrupteur(it)) } }
    remplir(R.id.journal) { addView(interrupteur(Reglage.JOURNAL_POSITIONS)) }
    remplir(R.id.preferences) { PREFERENCES.forEach { addView(interrupteur(it)) } }
  }

  private fun afficherDiction(): Unit = findViewById<LinearLayout>(R.id.dictions).puces(Diction.entries, virage.voix.diction, { getString(it.titre) }) {
    virage.voix.choisir(it)
    afficherDiction()
  }

  private fun reglerMusique(active: Boolean) {
    virage.reglages[Reglage.MUSIQUE] = active
    if (!active || musiqueAutorisee()) return
    AlertDialog.Builder(this).setTitle(R.string.montrer_musique).setMessage(R.string.musique_acces)
      .setPositiveButton(R.string.ouvrir_reglages) { _, _ -> demanderMusique() }
      .setNegativeButton(R.string.annuler) { dialogue, _ -> dialogue.cancel() }
      .setOnCancelListener {
        virage.reglages[Reglage.MUSIQUE] = false
        afficherReglages()
      }
      .ouvrir()
  }

  private fun demanderMusique() = startActivity(
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
        .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, ecouteMusique().flattenToString())
    } else {
      Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
    },
  )

  private fun LinearLayout.interrupteur(reglage: Reglage) =
    interrupteur(reglage.titre, reglage.detail, virage.reglages[reglage]) { virage.reglages[reglage] = it }

  private fun LinearLayout.interrupteur(titre: Int, detail: Int, actif: Boolean, changer: (Boolean) -> Unit) =
    (layoutInflater.inflate(R.layout.interrupteur, this, false) as Switch).apply {
      decrire(titre, detail)
      isChecked = actif
      setOnCheckedChangeListener { _, valeur -> changer(valeur) }
    }

  private fun afficherApparence(): Unit = findViewById<LinearLayout>(R.id.apparences).puces(Apparence.entries, virage.reglages.apparence, { getString(it.titre) }) {
    virage.reglages.apparence = it
    afficherApparence()
    suivreApparence()
  }

  private fun afficherEssences(): Unit = findViewById<LinearLayout>(R.id.essences).puces(Essence.entries, virage.reglages.essence, Essence::nom) {
    virage.reglages.essence = it
    afficherEssences()
  }

  private fun afficherConsommation() {
    val litres = virage.reglages.consommation
    findViewById<View>(R.id.consommation).ligne(
      R.drawable.ic_carburant,
      getString(if (litres == null) R.string.consommation_absente else R.string.ta_consommation),
      litres?.let { getString(R.string.consommation, texteConso(it)) }.orEmpty(),
    ) { modifierConsommation() }
  }

  private fun modifierConsommation() = saisir(
    R.string.consommation_titre, getString(R.string.consommation_detail), virage.reglages.consommation?.let(::texteConso).orEmpty(), R.string.consommation_refusee,
    if (virage.reglages.consommation == null) null else R.string.effacer,
    {
      virage.reglages.consommation = null
      afficherConsommation()
    },
    {
      inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
      keyListener = DigitsKeyListener.getInstance("0123456789,.")
    },
  ) { texte ->
    val litres = lireConso(texte)
    if (litres != null) virage.reglages.consommation = litres
    afficherConsommation()
    litres != null
  }

  private fun saisir(
    titre: Int, detail: String, valeur: String, refus: Int, retrait: Int?, retirer: () -> Unit, regler: EditText.() -> Unit = {}, enregistrer: (String) -> Boolean,
  ) {
    val vue = layoutInflater.inflate(R.layout.saisie, null)
    val erreur = vue.findViewById<TextView>(R.id.erreur)
    val champ = vue.findViewById<EditText>(R.id.champ).apply {
      regler()
      hint = getString(titre)
      setText(valeur)
      setSelection(length())
      doAfterTextChanged { erreur.isVisible = false }
    }
    val fenetre = AlertDialog.Builder(this).setTitle(titre).setMessage(detail).setView(vue)
      .setPositiveButton(R.string.enregistrer, null)
      .setNegativeButton(R.string.annuler, null)
      .apply { if (retrait != null) setNeutralButton(retrait) { _, _ -> retirer() } }
      .ouvrir()
    fenetre.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
      if (enregistrer(champ.text.toString().trim())) return@setOnClickListener fenetre.dismiss()
      erreur.setText(refus)
      erreur.isVisible = true
    }
  }

  private fun afficherLieux(): Unit = remplir(R.id.lieux) {
    Repere.entries.forEach { repere ->
      virage.carnet.lieux(repere).forEachIndexed { rang, lieu ->
        ajouterLigne().ligne(repere.icone, lieu.nom, lieu.detail) { modifier(repere, lieu, rang) }
      }
      ajouterLigne().ligne(R.drawable.ic_plus, getString(repere.ajouter)) {
        setResult(RESULT_OK, Intent().putExtra(AJOUTER, repere.name))
        finish()
      }
    }
  }

  private fun LinearLayout.ajouterLigne() = layoutInflater.inflate(R.layout.lieu, this, false).also(::addView)

  private fun modifier(repere: Repere, lieu: Lieu, rang: Int) = saisir(
    R.string.nom_lieu, lieu.detail, lieu.nom, R.string.nom_lieu_vide, R.string.supprimer,
    {
      virage.carnet.retirer(repere, lieu)
      afficherLieux()
      proposerAnnulation(getString(R.string.lieu_supprime, lieu.nom)) {
        virage.carnet.remettre(repere, lieu, rang)
        afficherLieux()
      }
    },
  ) { nom ->
    if (nom.isNotEmpty()) virage.carnet.renommer(repere, lieu, nom)
    afficherLieux()
    nom.isNotEmpty()
  }

  private fun proposerAnnulation(texte: String, annuler: () -> Unit) {
    val barre = findViewById<View>(R.id.annulation)
    barre.isVisible = true
    findViewById<TextView>(R.id.supprime).text = texte
    findViewById<View>(R.id.annuler).setOnClickListener {
      annulation?.cancel()
      barre.isVisible = false
      annuler()
    }
    annulation?.cancel()
    annulation = lifecycleScope.launch {
      delay(getSystemService(AccessibilityManager::class.java).getRecommendedTimeoutMillis(ANNULATION_MS, AccessibilityManager.FLAG_CONTENT_CONTROLS or AccessibilityManager.FLAG_CONTENT_TEXT).toLong())
      barre.isVisible = false
    }
  }

  private fun remplir(liste: Int, contenu: LinearLayout.() -> Unit) = findViewById<LinearLayout>(liste).run {
    removeAllViews()
    contenu()
  }
}

fun View.ligne(icone: Int, nom: String, detail: String = "", page: Boolean = false, couleur: Int = R.color.encre, faire: () -> Unit) {
  findViewById<ImageView>(R.id.image).run {
    setImageResource(icone)
    imageTintList = context.getColorStateList(couleur)
  }
  findViewById<TextView>(R.id.nom).run {
    text = nom
    setTextColor(context.getColor(couleur))
  }
  findViewById<TextView>(R.id.precision).run {
    text = detail
    isVisible = detail.isNotEmpty()
  }
  findViewById<View>(R.id.eloignement).isVisible = false
  if (page) findViewById<TextView>(R.id.valeur).setCompoundDrawablesRelativeWithIntrinsicBounds(0, 0, R.drawable.ic_ouvrir, 0)
  setOnClickListener { faire() }
  val marge = resources.getDimensionPixelSize(R.dimen.marge_groupe)
  updatePadding(left = marge, right = marge)
}

fun Switch.decrire(titre: Int, detail: Int) {
  text = SpannableStringBuilder(context.getString(titre)).append("\n").apply {
    val debut = length
    append(context.getString(detail))
    setSpan(RelativeSizeSpan(PART_DETAIL), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    setSpan(TypefaceSpan(resources.getFont(R.font.instrument)), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    setSpan(ForegroundColorSpan(context.getColor(R.color.gris)), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
  }
}

fun TextView.cocher() {
  setCompoundDrawablesRelativeWithIntrinsicBounds(R.drawable.ic_coche, 0, 0, 0)
  compoundDrawableTintList = context.getColorStateList(R.color.encre)
}

fun <T> LinearLayout.puces(choix: List<T>, choisi: T, nom: (T) -> String, choisir: (T) -> Unit) {
  removeAllViews()
  choix.forEach { valeur ->
    val puce = LayoutInflater.from(context).inflate(R.layout.puce, this, false) as Button
    puce.text = nom(valeur)
    puce.isSelected = valeur == choisi
    if (puce.isSelected) puce.cocher()
    puce.backgroundTintList = context.getColorStateList(if (puce.isSelected) R.color.choix else R.color.papier_3)
    puce.setOnClickListener { choisir(valeur) }
    addView(puce)
  }
}
