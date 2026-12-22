package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException

private const val PAUSE_RECALCUL_MS = 15_000L
private const val ADIEU_MS = 10_000L
private const val VITESSE_AVEC_CAP = 2f

suspend fun Virage.guider(voix: Voix, arriver: () -> Unit) = enRoute.collectLatest { route ->
  retardS.value = 0
  parcouru = 0.0
  if (route == null || route.trajet.manoeuvres.isEmpty() || route.trajet.trace.size < 2) {
    guidage.value = null
    return@collectLatest
  }
  var arrive = false
  val guide = Guide(route.trajet)
  var recalcul: Job? = null
  var dernier = Long.MIN_VALUE / 2
  coroutineScope {
    positions.takeWhile { !arrive }.collect { position ->
      val (etape, texte) = guide.avancer(
        position.latitude, position.longitude, position.accuracy.toDouble(), position.speed.toDouble(), System.currentTimeMillis(),
      )
      parcouru = guide.parcouru
      guidage.value = etape.avecRetard(retardS.value)
      arrive = etape.arrive
      texte?.let(voix::dire)
      if (etape.horsRoute && recalcul?.isActive != true && SystemClock.elapsedRealtime() - dernier > PAUSE_RECALCUL_MS) {
        dernier = SystemClock.elapsedRealtime()
        recalcul = launch { recalculer(route, position)?.let { enRoute.compareAndSet(route, it) } }
      }
    }
    recalcul?.cancel()
  }
  delay(ADIEU_MS)
  arriver()
}

fun Guidage.avecRetard(secondes: Int) = copy(resteS = resteS + secondes, heure = heure + secondes / 60 * 60_000L)

private suspend fun Virage.recalculer(route: EnRoute, position: Location): EnRoute? = try {
  val cap = position.bearing.toInt().mod(360).takeIf { position.hasBearing() && position.speed > VITESSE_AVEC_CAP }
  val trajets = withContext(Dispatchers.IO) { demanderTrajets(session, position.latitude, position.longitude, route.arrivee, cap) }
  route.copy(trajet = trajets.firstOrNull { it.sansPeage == route.trajet.sansPeage } ?: trajets.first())
} catch (_: IOException) {
  null
} catch (_: JSONException) {
  null
} catch (_: Refus) {
  null
} catch (_: NonConnecte) {
  null
}
