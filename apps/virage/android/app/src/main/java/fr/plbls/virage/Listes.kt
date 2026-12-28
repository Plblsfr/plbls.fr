package fr.plbls.virage

import android.content.Context
import androidx.car.app.CarContext
import androidx.car.app.CarToast
import androidx.car.app.Screen
import androidx.car.app.constraints.ConstraintManager
import androidx.car.app.model.Action
import androidx.car.app.model.CarColor
import androidx.car.app.model.CarIcon
import androidx.car.app.model.Header
import androidx.car.app.model.ItemList
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.Row
import androidx.car.app.model.SearchTemplate
import androidx.car.app.model.Template
import androidx.car.app.navigation.model.MapWithContentTemplate
import androidx.car.app.versioning.CarAppApiLevels
import androidx.core.graphics.drawable.IconCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.launch

private const val LIGNES = 6
private const val DERNIERS_GARDES = 1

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

  protected fun ligne(titre: String, details: List<String>, icone: Int, teinte: Int? = null, faire: () -> Unit): Row {
    val image = CarIcon.Builder(IconCompat.createWithResource(carContext, icone))
    teinte?.let { image.setTint(CarColor.createCustom(it, it)) }
    val ligne = Row.Builder().setTitle(titre).setOnClickListener(faire).setImage(image.build(), Row.IMAGE_TYPE_ICON)
    details.filter(String::isNotEmpty).forEach(ligne::addText)
    return ligne.build()
  }

  protected fun ligne(lieu: Lieu, icone: Int, faire: () -> Unit = { screenManager.push(EcranTrajets(carContext, lieu)) }) = ligne(
    listOf(lieu.valeur, lieu.nom).filter(String::isNotEmpty).joinToString(", "),
    listOf(listOfNotNull(lieu.distanceM?.let(::texteDistance), lieu.detail.takeIf(String::isNotEmpty)).joinToString(", "), lieu.note),
    icone, faire = faire,
  )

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

class EcranDestinations(contexte: CarContext, private val vise: Lieu? = null, private val demande: String? = null) :
  EcranListe(contexte), SearchTemplate.SearchCallback {
  private val virage = contexte.virage
  private var trouves: List<Lieu>? = null
  private var message = R.string.aucun_lieu
  private var tache: Job? = null
  private var direct = demande != null

  init {
    lifecycleScope.launch { merge(virage.proposition, virage.aReprendre()).collect { invalidate() } }
    if (demande != null) chercher(demande, 0)
  }

  override fun onGetTemplate(): Template {
    val modele = SearchTemplate.Builder(this).setHeaderAction(Action.BACK)
      .setSearchHint(carContext.getString(R.string.ou_aller)).setShowKeyboardByDefault(false)
    demande?.let(modele::setInitialSearchText)
    return (if (occupe || tache?.isActive == true) modele.setLoading(true) else modele.setItemList(liste())).build()
  }

  override fun onSearchTextChanged(texte: String) = chercher(texte, PAUSE_DE_FRAPPE_MS)

  override fun onSearchSubmitted(texte: String) = chercher(texte, 0)

  private fun chercher(texte: String, pause: Long) {
    tache?.cancel()
    tache = null
    trouves = null
    if (texte.trim().length >= LETTRES_MIN) {
      tache = lifecycleScope.launch {
        delay(pause)
        val ici = virage.positions.replayCache.lastOrNull() ?: virage.positionFraiche()
        val lieux = tenter { chercherLieux(virage.session, texte.trim(), ici) }.valeur
        message = if (lieux == null) R.string.recherche_impossible else R.string.aucun_lieu
        trouves = lieux.orEmpty()
        tache = null
        invalidate()
        if (direct && lieux?.size == 1) screenManager.push(EcranTrajets(carContext, lieux.first()))
        direct = false
      }
    }
    invalidate()
  }

  override fun vide() = if (trouves == null) R.string.ou_aller else message

  override fun lignes(): List<Row> {
    trouves?.let { return it.map { lieu -> ligne(lieu, R.drawable.ic_lieu) } }
    val carnet = virage.carnet
    val reperes = Repere.entries.associateWith(carnet::lieux).filterValues { it.isNotEmpty() }
    val derniers = carnet.derniers.value.filterNot { dernier -> reperes.values.flatten().any(dernier::memeEndroit) }
    return partager(
      listOfNotNull(detour(), vise?.let { ligne(it, R.drawable.ic_lieu) }, reprise()) + reperes.map { (repere, lieux) -> repere(repere, lieux) } + services(),
      derniers.map { ligne(it, R.drawable.ic_lieu) },
      limite,
    )
  }

  private fun detour(): Row? = virage.proposition.value?.let {
    ligne(carContext.getString(R.string.autre_trajet), listOf(virage.arriveeOffre(it), virage.texteOffre(it)), R.drawable.ic_trajet) {
      virage.accepterDetour()
      screenManager.popToRoot()
    }
  }

  private fun reprise(): Row? {
    val reprise = virage.run { carnet.reprise.value.takeIf { enRoute.value == null } }
    if (reprise == null || reprise.jusqua < System.currentTimeMillis()) return null
    return ligne(carContext.getString(R.string.reprendre_vers, reprise.route.arrivee.nom), emptyList(), R.drawable.ic_trajet) {
      lancer { virage.reprendre(reprise.route).raison }
    }
  }

  private fun repere(repere: Repere, lieux: List<Lieu>) = if (lieux.size == 1) ligne(lieux.first(), repere.icone)
  else ligne(carContext.getString(repere.liste), emptyList(), repere.icone) {
    screenManager.push(EcranLieux(carContext, repere.liste, repere.icone) { Essai(lieux) })
  }

  private fun services() = if (virage.enRoute.value != null) emptyList()
  else listOf(Genre.CARBURANT to R.drawable.ic_carburant, Genre.RECHARGE to R.drawable.ic_recharge).map { (genre, icone) ->
    ligne(carContext.getString(genre.titre), emptyList(), icone) {
      screenManager.push(EcranLieux(carContext, genre.titre, icone) { proches(genre) })
    }
  }

  private suspend fun proches(genre: Genre): Essai<List<Lieu>> {
    val ici = virage.positionFraiche() ?: return Essai(raison = R.string.position_attendue)
    return tenter(R.string.connexion_lieux) { demanderProches(virage.session, genre, virage.reglages.essence, ici) }
  }
}

class EcranLieux(contexte: CarContext, private val titre: Int, private val icone: Int, charger: suspend () -> Essai<List<Lieu>>) : EcranListe(contexte) {
  private var lieux: Essai<List<Lieu>>? = null

  init {
    lifecycleScope.launch {
      lieux = charger()
      invalidate()
    }
  }

  override fun onGetTemplate(): Template {
    val modele = ListTemplate.Builder().setHeader(Header.Builder().setTitle(carContext.getString(titre)).setStartHeaderAction(Action.BACK).build())
    return (if (lieux == null) modele.setLoading(true) else modele.setSingleList(liste())).build()
  }

  override fun vide() = lieux?.raison ?: R.string.aucun_proche

  override fun lignes() = lieux?.valeur.orEmpty().map { ligne(it, icone) }
}

data class Apercu(val arrivee: Lieu, val trajets: List<Trajet>, val choisi: Int)

class EcranTrajets(contexte: CarContext, lieu: Lieu) : EcranListe(contexte), DefaultLifecycleObserver {
  private val virage = contexte.virage
  private var arrivee = lieu.takeIf { it.nom.isNotEmpty() } ?: virage.pointSurLaCarte(lieu.latitude, lieu.longitude)
  private var essai: Essai<List<Trajet>>? = null

  init {
    lifecycle.addObserver(this)
    lifecycleScope.launch {
      val nomme = async { if (lieu.nom.isEmpty()) virage.nommer(arrivee) else arrivee }
      val recu = virage.trajets(virage.vers(arrivee))
      arrivee = nomme.await()
      essai = recu
      if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) montrer()
      invalidate()
    }
  }

  override fun onStart(owner: LifecycleOwner) = montrer()

  override fun onStop(owner: LifecycleOwner) {
    virage.apercu.value = null
  }

  private fun montrer() {
    val trajets = essai?.valeur.orEmpty()
    virage.apercu.value = Apercu(arrivee, trajets, meilleur(trajets))
  }

  override fun onGetTemplate(): Template {
    val modele = ListTemplate.Builder().setHeader(Header.Builder().setTitle(arrivee.nom).setStartHeaderAction(Action.BACK).build())
    val contenu = (if (essai == null) modele.setLoading(true) else modele.setSingleList(liste())).build()
    return if (carContext.carAppApiLevel < CarAppApiLevels.LEVEL_7) contenu else MapWithContentTemplate.Builder().setContentTemplate(contenu).build()
  }

  override fun vide() = essai?.raison ?: R.string.sans_trajet

  override fun lignes(): List<Row> {
    val trajets = essai?.valeur.orEmpty()
    val conseille = trajets.getOrNull(meilleur(trajets))
    val maintenant = System.currentTimeMillis()
    return trajets.sortedByDescending { it === conseille }.map { trajet ->
      ligne(
        listOfNotNull(carContext.arriveeTrajet(trajet, maintenant), totalTrajet(trajet)).joinToString(", "),
        listOf(
          listOf(texteDuree(trajet.totalS), texteDistance(trajet.distanceM), carContext.getString(titreTrajet(trajet))).joinToString(", "),
          carContext.coutsTrajet(trajet).reduce { debut, suite -> "$debut, ${suite.replaceFirstChar(Char::lowercase)}" },
        ),
        R.drawable.ic_trajet,
        teinte = carContext.getColor(R.color.rose_fonce).takeIf { trajet === conseille },
      ) {
        virage.run { partir(vers(arrivee, trajet)) }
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
  getString(R.string.heure_arrivee, texteHeure(depuis + trajet.totalS * 1000L))

fun Context.coutsTrajet(trajet: Trajet): List<String> =
  if (trajet.genre == HORS_RESEAU) listOf(getString(R.string.couts_inconnus)) else etatTrajet(trajet) + detailCouts(trajet)

private fun Context.etatTrajet(trajet: Trajet): List<String> = listOfNotNull(
  getString(R.string.route_fermee).takeIf { trajet.fermeture },
  texteDuree(trajet.retardS).takeIf { trajet.retardS >= 60 }?.let { getString(R.string.bouchons, it) },
  getString(if (trajet.retardS >= 60) R.string.bouchons_partiels else R.string.bouchons_inconnus).takeIf { trajet.bouchonsInconnus },
  trajet.bouchonsConnusM?.let { if (it == 0) getString(R.string.bouchons_inconnus) else getString(R.string.bouchons_connus, texteDistance(it)) },
  trajet.radars?.let { if (it == 0) getString(R.string.radars_aucun) else resources.getQuantityString(R.plurals.radars, it, it) },
)

private fun Context.detailCouts(trajet: Trajet): String =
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
      ?.let { ligne(carContext.getString(R.string.retirer_etape), listOf(it.nom), R.drawable.ic_effacer) { passer(null) } }
    return listOfNotNull(retrait) + stations?.valeur.orEmpty().map { station -> ligne(station, R.drawable.ic_carburant) { passer(station) } }
  }

  private fun passer(etape: Lieu?) = lancer { carContext.virage.passerPar(etape) }
}
