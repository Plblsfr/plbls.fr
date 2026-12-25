package fr.plbls.virage

import android.app.AlertDialog
import android.app.DatePickerDialog
import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.lifecycle.lifecycleScope
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val PERIODE = "periode"
private const val DU = "du"
private const val AU = "au"

class EcranStatistiques : Ecran() {
  private var periode = Periode.TOTAL
  private var au = LocalDate.now()
  private var du = au.minusDays(29)
  private var lecture: Job? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    window.isNavigationBarContrastEnforced = false
    setContentView(R.layout.statistiques)
    savedInstanceState?.run {
      periode = Periode.valueOf(getString(PERIODE)!!)
      du = LocalDate.parse(getString(DU))
      au = LocalDate.parse(getString(AU))
    }
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(R.id.page)) { vue, marges ->
      val barres = marges.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      vue.updatePadding(top = barres.top, bottom = barres.bottom)
      marges
    }
    findViewById<View>(R.id.retour).setOnClickListener { finish() }
    findViewById<View>(R.id.reessayer).setOnClickListener { lire() }
    findViewById<Button>(R.id.du).setOnClickListener { choisir(du) { du = it } }
    findViewById<Button>(R.id.au).setOnClickListener { choisir(au) { au = it } }
    findViewById<Switch>(R.id.accord).run {
      decrire(R.string.stats_accord, R.string.stats_accord_detail)
      isChecked = virage.statistiques.accord
      setOnClickListener { if (isChecked) demanderAccord() else retirerAccord() }
    }
    findViewById<View>(R.id.effacer).ligne(R.drawable.ic_supprimer, getString(R.string.effacer_stats), couleur = R.color.danger) {
      AlertDialog.Builder(this).setTitle(R.string.effacer_stats).setMessage(R.string.effacer_stats_detail)
        .setPositiveButton(R.string.effacer) { _, _ -> effacer() }
        .setNegativeButton(R.string.annuler, null)
        .ouvrir()
    }
    afficherPeriode()
  }

  override fun onSaveInstanceState(outState: Bundle) {
    super.onSaveInstanceState(outState)
    outState.putString(PERIODE, periode.name)
    outState.putString(DU, du.toString())
    outState.putString(AU, au.toString())
  }

  private fun afficherPeriode() {
    findViewById<LinearLayout>(R.id.periodes).puces(Periode.entries, periode, { getString(it.titre) }) {
      periode = it
      afficherPeriode()
    }
    findViewById<View>(R.id.dates).isVisible = periode == Periode.DATES
    findViewById<Button>(R.id.du).text = getString(R.string.du, texteJour(du))
    findViewById<Button>(R.id.au).text = getString(R.string.au, texteJour(au))
    lire()
  }

  private fun choisir(jour: LocalDate, retenir: (LocalDate) -> Unit) = DatePickerDialog(
    this,
    { _, annee, mois, date ->
      retenir(LocalDate.of(annee, mois + 1, date))
      if (du > au) du = au.also { au = du }
      afficherPeriode()
    },
    jour.year, jour.monthValue - 1, jour.dayOfMonth,
  ).apply { datePicker.maxDate = LocalDate.now().atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli() }.show()

  private fun lire() {
    lecture?.cancel()
    montrer(emptyList(), getString(R.string.chargement))
    lecture = lifecycleScope.launch {
      virage.statistiques.envoyer()
      val essai = tenter(R.string.stats_connexion) { lireBilan(lireSablier(virage.session, cheminStats(periode, du, au))) }
      val groupes = essai.valeur.orEmpty()
      montrer(groupes, essai.raison?.let(::getString) ?: getString(R.string.stats_vides).takeIf { groupes.isEmpty() })
      findViewById<View>(R.id.reessayer).isVisible = essai.raison != null
    }
  }

  fun montrer(groupes: List<Groupe>, message: String?) {
    findViewById<View>(R.id.reessayer).isVisible = false
    findViewById<TextView>(R.id.message).run {
      isVisible = message != null
      text = message
    }
    findViewById<LinearLayout>(R.id.groupes).run {
      removeAllViews()
      groupes.forEach { addView(carte(it)) }
    }
    val attente = virage.statistiques.enAttente
    findViewById<TextView>(R.id.attente).run {
      isVisible = attente > 0
      text = resources.getQuantityString(R.plurals.stats_en_attente, attente, attente)
    }
  }

  private fun LinearLayout.carte(groupe: Groupe) = (layoutInflater.inflate(R.layout.groupe, this, false) as LinearLayout).apply {
    findViewById<TextView>(R.id.titre).setText(groupe.titre)
    findViewById<TextView>(R.id.chiffre).text = groupe.chiffre
    groupe.mesures.forEach { (titre, valeur) ->
      val ligne = layoutInflater.inflate(R.layout.mesure, this, false)
      ligne.findViewById<TextView>(R.id.titre).setText(titre)
      ligne.findViewById<TextView>(R.id.valeur).text = valeur
      addView(ligne)
    }
  }

  private fun demanderAccord() {
    fun refuser() {
      findViewById<Switch>(R.id.accord).isChecked = false
    }
    AlertDialog.Builder(this).setTitle(R.string.stats_accord).setMessage(R.string.stats_accord_demande)
      .setPositiveButton(R.string.stats_accepter) { _, _ -> virage.statistiques.accord = true }
      .setNegativeButton(R.string.annuler) { _, _ -> refuser() }
      .setOnCancelListener { refuser() }
      .ouvrir()
  }

  private fun retirerAccord() {
    virage.statistiques.accord = false
    AlertDialog.Builder(this).setTitle(R.string.stats_arretees).setMessage(R.string.stats_arretees_detail)
      .setPositiveButton(R.string.effacer) { _, _ -> effacer() }
      .setNegativeButton(R.string.stats_garder, null)
      .ouvrir()
  }

  private fun effacer() {
    lifecycleScope.launch {
      val efface = virage.statistiques.effacer()
      if (efface) {
        lecture?.cancel()
        montrer(emptyList(), getString(R.string.stats_vides))
      }
      Toast.makeText(this@EcranStatistiques, if (efface) R.string.stats_effacees else R.string.stats_non_effacees, Toast.LENGTH_LONG).show()
    }
  }
}
