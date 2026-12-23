package fr.plbls.virage

import android.location.Location
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import org.maplibre.geojson.Point

private const val PREMIER_ESSAI_MS = 60_000L
private const val ENTRE_ESSAIS_MS = 5 * 60_000L
private const val PROPOSITION_MS = 45_000L
private const val RETARD_MIN_S = 180
private const val GAIN_MIN_S = 120

data class Proposition(val route: EnRoute, val gainS: Int, val fermeture: Boolean)

fun choisirDetour(trajets: List<Trajet>, resteS: Int, fermeture: Boolean, alertes: List<Alerte>): Pair<Trajet, Int>? {
  val meilleur = trajets.filterNot { it.fermeture || reperer(alertes, Ligne(it.trace)).any(Reperee::fermee) }.minByOrNull(Trajet::totalS) ?: return null
  val gain = resteS - meilleur.totalS
  return (meilleur to gain).takeIf { fermeture || gain >= GAIN_MIN_S }
}

suspend fun Virage.contourner(voix: Voix) = enRoute.collectLatest { route ->
  proposition.value = null
  if (route == null) return@collectLatest
  delay(PREMIER_ESSAI_MS)
  while (true) {
    val fermeture = fermeture.value
    if ((retardS.value >= RETARD_MIN_S || fermeture) && guidage.value?.horsRoute == false) {
      val position = positions.first()
      val suite = route.copy(etape = etapeRestante)
      val trajets = tenter { demanderTrajets(session, position, suite) }.valeur.orEmpty()
      val reste = guidage.value?.resteS
      val detour = reste?.let {
        withContext(Dispatchers.Default) {
          choisirDetour(trajets.filter { t -> route.eviterPeages || !t.sansPeage }, it, fermeture, bulletin.value?.alertes.orEmpty())
        }
      }
      if (detour != null) {
        val (trajet, gain) = detour
        val offre = Proposition(suite.copy(trajet = trajet), gain, fermeture)
        proposition.value = offre
        voix.dire(getString(R.string.detour_voix, texteOffre(offre)))
        delay(PROPOSITION_MS)
        proposition.value = null
      }
    }
    delay(ENTRE_ESSAIS_MS)
  }
}

fun Virage.texteOffre(offre: Proposition): String {
  val minutes = (offre.gainS / 60.0).roundToInt()
  return if (offre.fermeture || minutes < 1) getString(R.string.detour_ferme) else resources.getQuantityString(R.plurals.detour_gain, minutes, minutes)
}

fun Virage.accepterDetour() {
  proposition.value?.let { enRoute.compareAndSet(enRoute.value, it.route) }
}

fun Virage.pointSurLaCarte(latitude: Double, longitude: Double) =
  Lieu(getString(R.string.point_carte), String.format(Locale.ROOT, "%.5f, %.5f", latitude, longitude), latitude, longitude)

suspend fun Virage.nommer(point: Lieu): Lieu = tenter { nommerPoint(point.latitude, point.longitude) }.valeur ?: point

suspend fun Virage.partirVers(arrivee: Lieu, position: Location): Int? {
  val essai = trajets(position, vers(arrivee))
  val trajets = essai.valeur ?: return essai.raison
  partir(vers(arrivee, trajets[meilleur(trajets)]))
  return null
}

fun Virage.partir(route: EnRoute) {
  carnet.noter(route.arrivee)
  enRoute.value = route
  ServiceTrajet.demarrer(this)
}

fun meilleur(trajets: List<Trajet>): Int =
  trajets.indices.filterNot { trajets[it].sansPeage || trajets[it].fermeture }.minByOrNull { trajets[it].totalS } ?: 0

suspend fun Virage.passerPar(etape: Lieu, position: Location): Int? {
  val route = enRoute.value ?: return R.string.trajet_fini
  val avecEtape = route.copy(etape = etape)
  val essai = trajets(position, avecEtape)
  val trajets = essai.valeur ?: return essai.raison
  enRoute.compareAndSet(route, avecEtape.copy(trajet = retrouver(trajets, route.trajet)))
  return null
}

suspend fun Virage.stationsDuTrajet(essence: Essence): Essai<List<Lieu>> {
  val ligne = enRoute.value?.trajet?.trace?.takeIf { it.size > 1 }?.let(::Ligne) ?: return Essai(raison = R.string.trajet_fini)
  val depuis = parcouru
  val reste: List<Point> = listOf(ligne.point(depuis)) + ligne.points.filterIndexed { i, _ -> ligne.cumul[i] > depuis }
  return tenter(R.string.connexion_lieux) { demanderStations(session, essence, reste) }
}
