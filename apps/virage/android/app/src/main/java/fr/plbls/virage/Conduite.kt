package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.launch
import org.maplibre.geojson.Point

private const val PAUSE_RECALCUL_MS = 15_000L
private const val ATTENTE_RECALCUL_MS = 15_000
private const val ADIEU_MS = 10_000L
private const val ETAPE_M = 150.0

suspend fun Virage.guider(voix: Voix, arriver: () -> Unit) = enRoute.collectLatest { route ->
  retardS.value = 0
  parcouru = 0.0
  val trajet = route?.trajet
  if (route == null || trajet == null || trajet.manoeuvres.isEmpty() || trajet.trace.size < 2) {
    guidage.value = null
    return@collectLatest
  }
  var arrive = false
  val guide = Guide(trajet)
  etapeRestante = route.etape
  var recalcul: Job? = null
  var dernier = Long.MIN_VALUE / 2
  coroutineScope {
    positions.takeWhile { !arrive }.collect { position ->
      val (etape, texte) = guide.avancer(
        position.latitude, position.longitude, position.accuracy.toDouble(), position.speed.toDouble(), System.currentTimeMillis(),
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

private suspend fun Virage.recalculer(route: EnRoute, position: Location): EnRoute? =
  trajets(position, route, ATTENTE_RECALCUL_MS).valeur?.let { route.copy(trajet = retrouver(it, route.trajet)) }
