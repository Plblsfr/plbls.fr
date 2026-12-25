package fr.plbls.virage

import android.content.Context
import java.util.Locale
import kotlin.math.absoluteValue
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.transformLatest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.maplibre.geojson.Point

private const val PREMIER_ESSAI_MS = 60_000L
private const val ENTRE_ESSAIS_MS = 5 * 60_000L
const val PROPOSITION_MS = 45_000L
private const val PATIENCE_CALME_MS = 2 * 60_000L
private const val CALME_S = 40
private const val CALME_COURT_S = 20
private const val ALLURE_MIN = 8.0
private const val RETARD_MIN_S = 180
private const val GAIN_MIN_S = 120
private const val PAS_M = 500.0
private const val SAUT_M = 2000.0
private const val COULOIR_M = 45.0
private const val BOUT_M = 200.0

data class Proposition(
  val route: EnRoute,
  val gainS: Int,
  val fermeture: Boolean,
  val actuel: Trajet? = null,
  val quitte: List<Point> = emptyList(),
  val faite: Long = System.currentTimeMillis(),
) {
  val jusqua get() = faite + PROPOSITION_MS
  val minutes get() = (gainS / 60.0).roundToInt()
  val ecartPeage get() = actuel?.let { avant -> route.trajet?.let { it.peageCents - avant.peageCents } }
}

fun calme(distanceM: Int, vitesse: Double, secondes: Int) = distanceM >= secondes * max(vitesse, ALLURE_MIN)

fun choisirDetour(trajets: List<Trajet>, resteS: Int, fermeture: Boolean, alertes: List<Alerte>): Pair<Trajet, Int>? {
  val meilleur = trajets.filterNot { it.fermeture || it.bouchonsInconnus && !fermeture || reperer(alertes, Ligne(it.trace)).any(Reperee::fermee) }.minByOrNull(Trajet::totalS) ?: return null
  val gain = resteS - meilleur.totalS
  return (meilleur to gain).takeIf { fermeture || gain >= GAIN_MIN_S }
}

fun Ligne.memeRoute(depuis: Double, trace: List<Point>): Boolean {
  val autre = Ligne(trace)
  var lieu = depuis
  for (i in 0..ceil(autre.longueur / PAS_M).toInt()) {
    val point = autre.point((i * PAS_M).coerceAtMost(autre.longueur))
    val (ecart, ici) = projeter(point.latitude(), point.longitude(), lieu - PAS_M, lieu + SAUT_M, lieu)
    if (ecart > COULOIR_M) return false
    lieu = ici
  }
  return longueur - lieu < BOUT_M
}

suspend fun Virage.contourner(voix: Voix) = enRoute.collectLatest { route ->
  proposition.value = null
  if (route == null) return@collectLatest
  delay(PREMIER_ESSAI_MS)
  var connues = emptyList<Point>()
  while (true) {
    if ((circulation.procheS >= RETARD_MIN_S || circulation.fermetures.value.isNotEmpty()) && surLeTrajet()) {
      attendreLeCalme()
      connues = circulation.fermetures.value
      val fermeture = connues.isNotEmpty()
      val depuis = parcouru
      val position = positions.first()
      val suite = route.copy(etape = etapeRestante)
      val trajets = tenter { demanderTrajets(position, suite) }.valeur.orEmpty()
      val ligne = circulation.ligne
      val actuel = withContext(Dispatchers.Default) { trajets.firstOrNull { ligne?.memeRoute(depuis, it.trace) == true } }
      actuel?.let(circulation::confirmer)
      val reste = actuel?.totalS ?: guidage.value?.let { it.resteS - circulation.retardS.value + circulation.procheS }
      val detour = reste?.let {
        withContext(Dispatchers.Default) {
          choisirDetour(trajets.filter { t -> route.eviterPeages || !t.sansPeage }, it, fermeture, bulletin.value?.alertes.orEmpty())
        }
      }
      if (detour != null) {
        val (trajet, gain) = detour
        val quitte = withContext(Dispatchers.Default) { ecartee(trajet.trace, listOf(route.trajet?.trace.orEmpty())) }
        val offre = Proposition(suite.copy(trajet = trajet), gain, fermeture, actuel, quitte)
        proposition.value = offre
        voix.dire(getString(R.string.detour_voix, direOffre(offre)))
        delay(PROPOSITION_MS)
        proposition.value = null
      }
    }
    withTimeoutOrNull(ENTRE_ESSAIS_MS) {
      combine(circulation.fermetures, guidage, gpsPerdu) { fermees, _, _ -> fermetureNouvelle(fermees, connues) && surLeTrajet() }.first { it }
    }
  }
}

private suspend fun Virage.attendreLeCalme() {
  suspend fun attendre(secondes: Int, malgreAlerte: Boolean) = guidage.first {
    it != null && surLeTrajet() && (malgreAlerte || proche.value?.zone != false) && calme(it.distanceM, positions.replayCache.lastOrNull()?.speed?.toDouble() ?: 0.0, secondes)
  }
  withTimeoutOrNull(PATIENCE_CALME_MS) { attendre(CALME_S, false) } ?: attendre(CALME_COURT_S, true)
}

private fun Virage.surLeTrajet() = guidage.value?.horsRoute == false && !gpsPerdu.value

private fun Context.ecartOffre(offre: Proposition): String {
  val duree = texteDuree(offre.minutes.absoluteValue * 60)
  return when {
    offre.minutes == 0 -> getString(R.string.detour_meme_heure)
    offre.minutes > 0 -> getString(R.string.detour_plus_tot, duree)
    else -> getString(R.string.detour_plus_tard, duree)
  }
}

fun Context.etiqueterOffre(offre: Proposition?): List<Etiquette> =
  listOfNotNull(offre?.quitte?.let { it.getOrNull(it.size / 2) }?.let { Etiquette(ecartOffre(offre), it) })

fun Context.arriveeOffre(offre: Proposition): String = offre.route.trajet?.let { arriveeTrajet(it, offre.faite) }.orEmpty()

fun Context.texteOffre(offre: Proposition): String =
  listOfNotNull(getString(R.string.detour_ferme).takeIf { offre.fermeture }, ecartOffre(offre), peageOffre(offre)).joinToString(", ")

private fun Context.peageOffre(offre: Proposition): String? {
  val trajet = offre.route.trajet ?: return null
  val ecart = offre.ecartPeage
  if (ecart == null || trajet.peageCents == 0 && ecart == 0) return textePeage(trajet).replaceFirstChar(Char::lowercase)
  if (ecart == 0) return getString(R.string.detour_meme_peage)
  val estime = trajet.peageEstime || offre.actuel?.peageEstime == true
  val difference = "${if (ecart > 0) "+" else "−"} ${textePrix(ecart.absoluteValue)}".replace(' ', '\u00a0')
  return getString(if (estime) R.string.detour_peage_estime else R.string.detour_peage, difference)
}

private fun Context.direOffre(offre: Proposition): String {
  val duree = offre.minutes.absoluteValue
  val ecart = if (duree == 0) null else resources.getQuantityString(if (offre.minutes > 0) R.plurals.detour_gain else R.plurals.detour_cout, duree, duree)
  val peage = offre.ecartPeage ?: 0
  return listOfNotNull(
    getString(R.string.detour_ferme).takeIf { offre.fermeture || ecart == null },
    ecart,
    if (peage == 0) null else getString(if (peage > 0) R.string.detour_peage_en_plus else R.string.detour_peage_en_moins, textePrix(peage.absoluteValue)),
  ).joinToString(", ")
}

fun Virage.accepterDetour() {
  proposition.value?.let {
    if (!enRoute.compareAndSet(enRoute.value, it.route)) return
    statistiques.roulage?.detourner(it.gainS)
    journal.noter("detour_accepte", "gain_s" to it.gainS)
  }
}

fun Virage.pointSurLaCarte(latitude: Double, longitude: Double) =
  Lieu(getString(R.string.point_carte), String.format(Locale.ROOT, "%.5f, %.5f", latitude, longitude), latitude, longitude)

suspend fun Virage.nommer(point: Lieu): Lieu = tenter { nommerPoint(point.latitude, point.longitude) }.valeur ?: point

@OptIn(ExperimentalCoroutinesApi::class)
fun Virage.aReprendre(): Flow<EnRoute?> = combine(enRoute, carnet.reprise) { _, _ -> carnet.reprise.value.takeIf { enRoute.value == null } }
  .transformLatest { reprise ->
    val reste = (reprise?.jusqua ?: 0) - System.currentTimeMillis()
    if (reste > 0) {
      emit(reprise?.route)
      delay(reste)
    }
    emit(null)
  }

suspend fun Virage.reprendre(route: EnRoute): Essai<List<Trajet>> = trajets(route).also { essai ->
  essai.valeur?.let { partir(route.copy(trajet = it[meilleur(it)])) }
}

fun Virage.partir(route: EnRoute) {
  carnet.noter(route.arrivee)
  atteinte.value = null
  enRoute.value = route
  carnet.retenir(route)
  ServiceTrajet.demarrer(this)
}

fun Virage.arreterLeTrajet() {
  if (enRoute.value != null) carnet.arreter()
  ServiceTrajet.arreter(this)
}

fun meilleur(trajets: List<Trajet>): Int =
  trajets.indices.filterNot { trajets[it].sansPeage || trajets[it].fermeture }.minByOrNull { trajets[it].totalS } ?: 0

suspend fun Virage.passerPar(etape: Lieu?): Int? {
  val route = enRoute.value ?: return R.string.trajet_fini
  val avecEtape = route.copy(etape = etape)
  val essai = trajets(avecEtape)
  val trajets = essai.valeur ?: return essai.raison
  if (enRoute.value?.arrivee != route.arrivee) return R.string.trajet_fini
  enRoute.value = avecEtape.copy(trajet = retrouver(trajets, route.trajet))
  return null
}

suspend fun Virage.stationsDuTrajet(essence: Essence): Essai<List<Lieu>> {
  val route = enRoute.value
  val ligne = route?.trajet?.trace?.takeIf { it.size > 1 }?.let(::Ligne) ?: return Essai(raison = R.string.trajet_fini)
  val depuis = parcouru
  val reste: List<Point> = listOf(ligne.point(depuis)) + ligne.points.filterIndexed { i, _ -> ligne.cumul[i] > depuis }
  return tenter(R.string.connexion_lieux) { demanderStations(session, essence, reste, route) }
}
