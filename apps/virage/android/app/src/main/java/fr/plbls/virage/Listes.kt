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
import androidx.car.app.model.Template
import androidx.car.app.versioning.CarAppApiLevels
import androidx.core.graphics.drawable.IconCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

private const val LIGNES = 6

abstract class EcranListe(contexte: CarContext, private val titre: Int) : Screen(contexte) {
  private var occupe = false

  protected abstract val attente: Boolean

  protected abstract fun lignes(): List<Row>

  protected abstract fun vide(): Int

  override fun onGetTemplate(): Template {
    val modele = ListTemplate.Builder()
      .setHeader(Header.Builder().setTitle(carContext.getString(titre)).setStartHeaderAction(Action.BACK).build())
    if (occupe || attente) return modele.setLoading(true).build()
    val limite = if (carContext.carAppApiLevel < CarAppApiLevels.LEVEL_2) LIGNES
    else carContext.getCarService(ConstraintManager::class.java).getContentLimit(ConstraintManager.CONTENT_LIMIT_TYPE_LIST)
    val liste = ItemList.Builder().setNoItemsMessage(carContext.getString(vide()))
    lignes().take(limite).forEach(liste::addItem)
    return modele.setSingleList(liste.build()).build()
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

class EcranDestinations(contexte: CarContext) : EcranListe(contexte, R.string.aller) {
  override val attente = false

  override fun vide() = R.string.aucun_dernier

  override fun lignes(): List<Row> {
    val carnet = carContext.virage.carnet
    val reperes = listOf(Repere.MAISON to R.drawable.ic_maison, Repere.TRAVAIL to R.drawable.ic_travail).map { (repere, icone) ->
      val lieu = carnet.lieu(repere)
      ligne(carContext.getString(repere.nom), lieu?.nom.orEmpty(), icone) { aller(lieu) }
    }
    return reperes + carnet.derniers.value.map { ligne(it.nom, it.detail, R.drawable.ic_lieu) { aller(it) } }
  }

  private fun aller(lieu: Lieu?) = lancer {
    val position = carContext.virage.positions.replayCache.lastOrNull()
    when {
      lieu == null -> R.string.repere_absent
      position == null -> R.string.position_attendue
      else -> carContext.virage.partirVers(lieu, position)
    }
  }
}

class EcranStations(contexte: CarContext) : EcranListe(contexte, R.string.stations_trajet) {
  private var stations: Essai<List<Lieu>>? = null

  init {
    lifecycleScope.launch {
      stations = contexte.virage.stationsDuTrajet(contexte.virage.essence)
      invalidate()
    }
  }

  override val attente get() = stations == null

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
