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
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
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
import androidx.lifecycle.lifecycleScope
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

const val AJOUTER = "ajouter"

class EcranParametres : Ecran() {
  private val choixImage = registerForActivityResult(PickVisualMedia()) { importer(it, Forme.IMAGE) }
  private val choixModele = registerForActivityResult(OpenDocument()) { importer(it, Forme.MODELE) }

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
    findViewById<View>(R.id.statistiques).setOnClickListener { startActivity(Intent(this, EcranStatistiques::class.java)) }
    findViewById<View>(R.id.enregistrer_journal).setOnClickListener {
      if (virage.journal.vide()) prevenir(R.string.journal_vide) else choixJournal.launch(getString(R.string.journal_fichier))
    }
    findViewById<View>(R.id.effacer_journal).setOnClickListener { effacerJournal() }
    findViewById<View>(R.id.compte).isVisible = virage.session.connecte.value
    findViewById<View>(R.id.deconnexion).setOnClickListener { deconnecter() }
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
      .show()
  }

  private fun deconnecter() {
    AlertDialog.Builder(this).setTitle(R.string.deconnexion_titre).setMessage(R.string.deconnexion_detail)
      .setPositiveButton(R.string.se_deconnecter) { _, _ ->
        virage.statistiques.accord = false
        virage.session.deconnecter(virage.portee)
        virage.arreterLeTrajet()
        finish()
      }
      .setNegativeButton(R.string.annuler, null)
      .show()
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
      setOnClickListener { changer(fleche.copy(quarts = (fleche.quarts + 1) % 4)) }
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
    remplir(R.id.conduite) {
      addView(interrupteur(R.string.consignes_voix, R.string.consignes_voix_detail, !virage.voix.muette.value) { virage.voix.basculer() })
      CONDUITE.forEach { addView(interrupteur(it)) }
      addView(interrupteur(Reglage.MUSIQUE.titre, Reglage.MUSIQUE.detail, virage.musiqueVisible(), ::reglerMusique))
    }
    remplir(R.id.journal) { addView(interrupteur(Reglage.JOURNAL_POSITIONS)) }
    remplir(R.id.preferences) { PREFERENCES.forEach { addView(interrupteur(it)) } }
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
      .show()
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
      text = SpannableStringBuilder(getString(titre)).append("\n").apply {
        val debut = length
        append(getString(detail))
        setSpan(RelativeSizeSpan(0.85f), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        setSpan(TypefaceSpan(resources.getFont(R.font.instrument)), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        setSpan(ForegroundColorSpan(getColor(R.color.gris)), debut, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
      }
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

  private fun afficherConsommation() = findViewById<Button>(R.id.consommation).run {
    text = virage.reglages.consommation?.let { getString(R.string.consommation, texteConso(it)) } ?: getString(R.string.consommation_absente)
    setOnClickListener { modifierConsommation() }
  }

  private fun modifierConsommation() {
    val champ = EditText(this).apply {
      setText(virage.reglages.consommation?.let(::texteConso))
      setSelection(length())
      hint = getString(R.string.consommation_titre)
      inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
      keyListener = DigitsKeyListener.getInstance("0123456789,.")
    }
    AlertDialog.Builder(this).setTitle(R.string.consommation_titre).setMessage(R.string.consommation_detail)
      .setView(encadrer(champ))
      .setPositiveButton(R.string.enregistrer) { _, _ ->
        val litres = lireConso(champ.text.toString())
        if (litres == null) Toast.makeText(this, R.string.consommation_refusee, Toast.LENGTH_LONG).show()
        else virage.reglages.consommation = litres
        afficherConsommation()
      }
      .setNeutralButton(R.string.effacer) { _, _ ->
        virage.reglages.consommation = null
        afficherConsommation()
      }
      .setNegativeButton(R.string.annuler, null)
      .show()
  }

  private fun encadrer(champ: EditText) = FrameLayout(this).apply {
    val marge = resources.getDimensionPixelSize(R.dimen.marge_panneau)
    setPadding(marge, 0, marge, 0)
    addView(champ)
  }

  private fun afficherLieux(): Unit = remplir(R.id.lieux) {
    Repere.entries.forEach { repere ->
      virage.carnet.lieux(repere).forEach { lieu ->
        val ligne = layoutInflater.inflate(R.layout.lieu, this, false)
        ligne.findViewById<ImageView>(R.id.image).setImageResource(repere.icone)
        ligne.findViewById<TextView>(R.id.nom).text = lieu.nom
        ligne.findViewById<TextView>(R.id.precision).text = lieu.detail
        ligne.setOnClickListener { modifier(repere, lieu) }
        addView(ligne)
      }
      val ajouter = layoutInflater.inflate(R.layout.ajouter, this, false) as Button
      ajouter.setText(repere.ajouter)
      ajouter.setOnClickListener {
        setResult(RESULT_OK, Intent().putExtra(AJOUTER, repere.name))
        finish()
      }
      addView(ajouter)
    }
  }

  private fun modifier(repere: Repere, lieu: Lieu) {
    val champ = EditText(this).apply {
      setText(lieu.nom)
      setSelection(length())
      hint = getString(R.string.nom_lieu)
      inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
    }
    AlertDialog.Builder(this).setTitle(R.string.nom_lieu).setMessage(lieu.detail)
      .setView(encadrer(champ))
      .setPositiveButton(R.string.enregistrer) { _, _ ->
        val nom = champ.text.toString().trim()
        if (nom.isNotEmpty()) virage.carnet.renommer(repere, lieu, nom)
        afficherLieux()
      }
      .setNeutralButton(R.string.supprimer) { _, _ ->
        virage.carnet.retirer(repere, lieu)
        afficherLieux()
      }
      .setNegativeButton(R.string.annuler, null)
      .show()
  }

  private fun remplir(liste: Int, contenu: LinearLayout.() -> Unit) = findViewById<LinearLayout>(liste).run {
    removeAllViews()
    contenu()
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
