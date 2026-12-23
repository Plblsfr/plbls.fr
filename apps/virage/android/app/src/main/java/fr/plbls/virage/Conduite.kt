package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.maplibre.geojson.Point

private const val PAUSE_RECALCUL_MS = 8_000L
private const val PATIENCE_MS = 1_500L
private const val RETARD_AFFICHAGE_S = 1.0
private const val ATTENTE_RECALCUL_MS = 15_000
private const val ADIEU_MS = 10_000L
private const val ETAPE_M = 150.0

suspend fun Virage.guider(voix: Voix, arriver: () -> Unit) = enRoute.collectLatest { route ->
  retardS.value = 0
  parcouru = 0.0
  val trajet = route?.trajet
  suivie = null
  if (route == null || trajet == null || trajet.manoeuvres.isEmpty() || trajet.trace.size < 2) {
    guidage.value = null
    return@collectLatest
  }
  var arrive = false
  val guide = Guide(trajet)
  suivie = guide.ligne
  etapeRestante = route.etape
  var recalcul: Job? = null
  var dernier = Long.MIN_VALUE / 2
  coroutineScope {
    positions.takeWhile { !arrive }.collect { position ->
      val (etape, texte) = guide.avancer(
        position.latitude, position.longitude, position.accuracy.toDouble(), position.speed.toDouble(), System.currentTimeMillis(),
        position.capUtile(),
      )
      parcouru = guide.parcouru
      if (etapeRestante?.let { ecart(Point.fromLngLat(it.longitude, it.latitude), Point.fromLngLat(position.longitude, position.latitude)) < ETAPE_M } == true) {
        etapeRestante = null
      }
      guidage.value = etape.avecRetard(retardS.value)
      arrive = etape.arrive
      texte?.let(voix::dire)
      if (etape.horsRoute && recalcul?.isActive != true && SystemClock.elapsedRealtime() - dernier > PAUSE_RECALCUL_MS) {
        dernier = SystemClock.elapsedRealtime()
        recalcul = launch { recalculer(route.copy(etape = etapeRestante), position)?.let { enRoute.compareAndSet(route, it) } }
      }
    }
    recalcul?.cancel()
  }
  delay(ADIEU_MS)
  arriver()
}

fun Guidage.avecRetard(secondes: Int) = copy(resteS = resteS + secondes, heure = heure + secondes / 60 * 60_000L)

fun Virage.surLaRoute(position: Location): Location {
  val ligne = suivie ?: return position
  val (ecart, lieu) = ligne.projeter(position.latitude, position.longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru)
  if (ecart > ligne.tolerance(lieu, position.accuracy.toDouble(), position.capUtile())) return position
  val devant = (lieu + position.speed * RETARD_AFFICHAGE_S).coerceAtMost(ligne.longueur)
  val point = ligne.point(devant)
  return Location(position).apply {
    latitude = point.latitude()
    longitude = point.longitude()
    bearing = ligne.cap(devant).toFloat()
  }
}

fun Virage.suiteDuTrajet(): List<Pair<Double, Double>> {
  val ligne = suivie ?: return emptyList()
  val etape = guidage.value?.takeUnless { it.horsRoute || it.arrive } ?: return emptyList()
  return suite(ligne, parcouru, etape.distanceM)
}

private suspend fun Virage.recalculer(route: EnRoute, position: Location): EnRoute? {
  val serveur = portee.async { tenter { demanderTrajets(session, position, route, ATTENTE_RECALCUL_MS, recalcul = true) }.valeur }
  val telephone = portee.async(Dispatchers.IO) { secours.trajet(position, route) }
  val trajet = auPlusVite(serveur, telephone, PATIENCE_MS) { retrouver(it, route.trajet) } ?: return null
  return route.copy(trajet = trajet.copy(genre = if (trajet.genre == HORS_RESEAU) route.trajet?.genre ?: HORS_RESEAU else trajet.genre))
}

suspend fun <S : Any, T : Any> auPlusVite(serveur: Deferred<S?>, telephone: Deferred<T?>, patienceMs: Long, lire: (S) -> T): T? = try {
  withTimeoutOrNull(patienceMs) { serveur.await() }?.let(lire) ?: telephone.await() ?: serveur.await()?.let(lire)
} finally {
  serveur.cancel()
  telephone.cancel()
}
