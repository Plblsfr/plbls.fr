package fr.plbls.virage

import androidx.car.app.CarContext
import androidx.car.app.CarToast
import androidx.car.app.Screen
import androidx.car.app.constraints.ConstraintManager
import androidx.car.app.model.Action
import androidx.car.app.model.CarIcon
import androidx.car.app.model.Header
import androidx.car.app.model.ItemList
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.Row
import androidx.car.app.model.SearchTemplate
import androidx.car.app.model.Template
import androidx.car.app.versioning.CarAppApiLevels
import androidx.core.graphics.drawable.IconCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val LIGNES = 6

abstract class EcranListe(contexte: CarContext) : Screen(contexte) {
  protected var occupe = false
    private set

  protected abstract fun lignes(): List<Row>

  protected abstract fun vide(): Int

  protected fun liste(): ItemList {
    val limite = if (carContext.carAppApiLevel < CarAppApiLevels.LEVEL_2) LIGNES
    else carContext.getCarService(ConstraintManager::class.java).getContentLimit(ConstraintManager.CONTENT_LIMIT_TYPE_LIST)
    val liste = ItemList.Builder().setNoItemsMessage(carContext.getString(vide()))
    lignes().take(limite).forEach(liste::addItem)
    return liste.build()
  }

  protected fun ligne(titre: String, detail: String, icone: Int, faire: () -> Unit): Row {
    val ligne = Row.Builder().setTitle(titre).setOnClickListener(faire)
      .setImage(CarIcon.Builder(IconCompat.createWithResource(carContext, icone)).build(), Row.IMAGE_TYPE_ICON)
    if (detail.isNotEmpty()) ligne.addText(detail)
    return ligne.build()
  }

  protected fun lancer(faire: suspend () -> Int?) {
    if (occupe) return
    occupe = true
    invalidate()
    lifecycleScope.launch {
      val raison = faire()
      occupe = false
      if (raison == null) {
        screenManager.popToRoot()
      } else {
        CarToast.makeText(carContext, raison, CarToast.LENGTH_LONG).show()
        invalidate()
      }
    }
  }
}

class EcranDestinations(contexte: CarContext) : EcranListe(contexte), SearchTemplate.SearchCallback {
  private var trouves: List<Lieu>? = null
  private var message = R.string.aucun_lieu
  private var tache: Job? = null

  override fun onGetTemplate(): Template {
    val modele = SearchTemplate.Builder(this).setHeaderAction(Action.BACK)
      .setSearchHint(carContext.getString(R.string.ou_aller)).setShowKeyboardByDefault(false)
    return (if (occupe) modele.setLoading(true) else modele.setItemList(liste())).build()
  }

  override fun onSearchTextChanged(texte: String) = chercher(texte, PAUSE_DE_FRAPPE_MS)

  override fun onSearchSubmitted(texte: String) = chercher(texte, 0)

  private fun chercher(texte: String, pause: Long) {
    tache?.cancel()
    if (texte.trim().length < LETTRES_MIN) {
      trouves = null
      invalidate()
      return
    }
    tache = lifecycleScope.launch {
      delay(pause)
      val lieux = tenter { chercherLieux(carContext.virage.session, texte.trim(), carContext.virage.positions.replayCache.lastOrNull()) }.valeur
      message = if (lieux == null) R.string.recherche_impossible else R.string.aucun_lieu
      trouves = lieux.orEmpty()
      invalidate()
    }
  }

  override fun vide() = message

  override fun lignes(): List<Row> {
    trouves?.let { return it.map(::lieu) }
    val carnet = carContext.virage.carnet
    val reperes = Repere.entries.flatMap { repere ->
      val lieux = carnet.lieux(repere)
      if (lieux.isEmpty() && repere != Repere.FAVORI) listOf(ligne(carContext.getString(repere.nom), "", repere.icone) { aller(null) })
      else lieux.map { ligne(it.nom, it.detail, repere.icone) { aller(it) } }
    }
    return reperes + carnet.derniers.value.map(::lieu)
  }

  private fun lieu(lieu: Lieu) =
    ligne(lieu.nom, listOfNotNull(lieu.distanceM?.let(::texteDistance), lieu.detail).joinToString(", "), R.drawable.ic_lieu) { aller(lieu) }

  private fun aller(lieu: Lieu?) = lancer {
    val position = carContext.virage.positions.replayCache.lastOrNull()
    when {
      lieu == null -> R.string.repere_absent
      position == null -> R.string.position_attendue
      else -> carContext.virage.partirVers(lieu, position)
    }
  }
}

class EcranStations(contexte: CarContext) : EcranListe(contexte) {
  private var stations: Essai<List<Lieu>>? = null

  init {
    lifecycleScope.launch {
      stations = contexte.virage.stationsDuTrajet(contexte.virage.reglages.essence)
      invalidate()
    }
  }

  override fun onGetTemplate(): Template {
    val modele = ListTemplate.Builder()
      .setHeader(Header.Builder().setTitle(carContext.getString(R.string.stations_trajet)).setStartHeaderAction(Action.BACK).build())
    return (if (occupe || stations == null) modele.setLoading(true) else modele.setSingleList(liste())).build()
  }

  override fun vide() = stations?.raison ?: R.string.aucune_station

  override fun lignes() = stations?.valeur.orEmpty().map { station ->
    val detail = listOfNotNull(station.distanceM?.let(::texteDistance), station.detail).joinToString(", ")
    ligne("${station.valeur}, ${station.nom}", detail, R.drawable.ic_carburant) {
      lancer {
        val position = carContext.virage.positions.replayCache.lastOrNull()
        if (position == null) R.string.position_attendue else carContext.virage.passerPar(station, position)
      }
    }
  }
}
