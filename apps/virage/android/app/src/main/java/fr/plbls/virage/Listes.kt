package fr.plbls.virage

import android.content.Context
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
private const val DERNIERS_GARDES = 2

fun <T> partager(premiers: List<T>, derniers: List<T>, limite: Int): List<T> {
  val gardes = minOf(derniers.size, DERNIERS_GARDES)
  return (premiers.take(limite - gardes) + derniers).take(limite)
}

abstract class EcranListe(contexte: CarContext) : Screen(contexte) {
  protected var occupe = false
    private set

  protected val limite
    get() = if (carContext.carAppApiLevel < CarAppApiLevels.LEVEL_2) LIGNES
    else carContext.getCarService(ConstraintManager::class.java).getContentLimit(ConstraintManager.CONTENT_LIMIT_TYPE_LIST)

  protected abstract fun lignes(): List<Row>

  protected abstract fun vide(): Int

  protected fun liste(): ItemList {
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
    val gardes = Repere.entries.flatMap(carnet::lieux)
    val derniers = carnet.derniers.value.filterNot { dernier -> gardes.any(dernier::memeEndroit) }
    return partager(reprise() + reperes, derniers.map(::lieu), limite)
  }

  private fun lieu(lieu: Lieu) =
    ligne(lieu.nom, listOfNotNull(lieu.distanceM?.let(::texteDistance), lieu.detail).joinToString(", "), R.drawable.ic_lieu) { aller(lieu) }

  private fun reprise(): List<Row> {
    val reprise = carContext.virage.run { carnet.reprise.value.takeIf { enRoute.value == null } }
    if (reprise == null || reprise.jusqua < System.currentTimeMillis()) return emptyList()
    return listOf(
      ligne(carContext.getString(R.string.reprendre_vers, reprise.route.arrivee.nom), "", R.drawable.ic_trajet) {
        lancer { carContext.virage.reprendre(reprise.route).raison }
      },
    )
  }

  private fun aller(lieu: Lieu?) {
    if (lieu == null) CarToast.makeText(carContext, R.string.repere_absent, CarToast.LENGTH_LONG).show()
    else screenManager.push(EcranTrajets(carContext, lieu))
  }
}

class EcranTrajets(contexte: CarContext, private val arrivee: Lieu) : EcranListe(contexte) {
  private var essai: Essai<List<Trajet>>? = null

  init {
    lifecycleScope.launch {
      essai = contexte.virage.trajets(contexte.virage.vers(arrivee))
      invalidate()
    }
  }

  override fun onGetTemplate(): Template {
    val modele = ListTemplate.Builder().setHeader(Header.Builder().setTitle(arrivee.nom).setStartHeaderAction(Action.BACK).build())
    return (if (essai == null) modele.setLoading(true) else modele.setSingleList(liste())).build()
  }

  override fun vide() = essai?.raison ?: R.string.sans_trajet

  override fun lignes(): List<Row> {
    val trajets = essai?.valeur.orEmpty()
    val conseille = trajets.getOrNull(meilleur(trajets))
    return trajets.sortedByDescending { it === conseille }.map { trajet ->
      val titre = "${texteDuree(trajet.totalS)}, ${carContext.getString(titreTrajet(trajet))}"
      ligne(titre, (listOf(texteDistance(trajet.distanceM)) + carContext.coutsTrajet(trajet)).joinToString(", "), R.drawable.ic_trajet) {
        carContext.virage.run { partir(vers(arrivee, trajet)) }
        screenManager.popToRoot()
      }
    }
  }
}

fun titreTrajet(trajet: Trajet) = when (trajet.genre) {
  "sans_peage" -> R.string.sans_peage
  HORS_RESEAU -> R.string.hors_reseau
  "sans_bouchon" -> R.string.sans_bouchon
  else -> R.string.rapide
}

fun Context.arriveeTrajet(trajet: Trajet, depuis: Long = System.currentTimeMillis()): String =
  getString(R.string.arrivee_a, texteHeure(depuis + trajet.totalS * 1000L))

fun Context.coutsTrajet(trajet: Trajet): List<String> =
  if (trajet.genre == HORS_RESEAU) listOf(getString(R.string.couts_inconnus)) else etatTrajet(trajet) + texteTotal(trajet.totalCents) + detailCouts(trajet)

fun Context.etatTrajet(trajet: Trajet): List<String> = listOfNotNull(
  getString(R.string.route_fermee).takeIf { trajet.fermeture },
  texteDuree(trajet.retardS).takeIf { trajet.retardS >= 60 }?.let { getString(R.string.bouchons, it) },
  getString(if (trajet.retardS >= 60) R.string.bouchons_partiels else R.string.bouchons_inconnus).takeIf { trajet.bouchonsInconnus },
  trajet.bouchonsJusquaM?.let { getString(R.string.bouchons_jusqua, texteDistance(it)) },
)

fun Context.detailCouts(trajet: Trajet): String =
  "${textePeage(trajet)}, ${getString(R.string.carburant, textePrix(trajet.carburantCents)).replaceFirstChar(Char::lowercase)}"

fun Context.textePeage(trajet: Trajet): String = when {
  trajet.peageCents == 0 -> getString(R.string.peage_aucun)
  trajet.peageEstime -> getString(R.string.peage_estime, textePrix(trajet.peageCents))
  else -> getString(R.string.peage, textePrix(trajet.peageCents))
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

  override fun lignes(): List<Row> {
    val retrait = carContext.virage.run { etapeRestante.takeIf { enRoute.value != null } }
      ?.let { ligne(carContext.getString(R.string.retirer_etape), it.nom, R.drawable.ic_effacer) { passer(null) } }
    return listOfNotNull(retrait) + stations?.valeur.orEmpty().map { station ->
      val detail = listOfNotNull(station.distanceM?.let(::texteDistance), station.detail).joinToString(", ")
      ligne("${station.valeur}, ${station.nom}", detail, R.drawable.ic_carburant) { passer(station) }
    }
  }

  private fun passer(etape: Lieu?) = lancer { carContext.virage.passerPar(etape) }
}
