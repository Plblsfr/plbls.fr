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
private const val PAUSE_MAX_MS = 30_000L
private const val PATIENCE_MS = 1_500L
private const val RETARD_AFFICHAGE_S = 1.0
private const val ATTENTE_RECALCUL_MS = 15_000
private const val ADIEU_MS = 10_000L
private const val ETAPE_M = 150.0
private const val ETAPE_DEPASSEE_M = 1000.0

class Relances {
  private var dernier = Long.MIN_VALUE / 2
  private var pause = PAUSE_RECALCUL_MS
  val loin get() = pause > PAUSE_RECALCUL_MS

  fun demander(maintenant: Long): Boolean {
    if (maintenant - dernier <= pause) return false
    dernier = maintenant
    return true
  }

  fun aboutir() {
    pause = (2 * pause).coerceAtMost(PAUSE_MAX_MS)
  }

  fun revenir() {
    pause = PAUSE_RECALCUL_MS
  }
}

fun oubliEtape(ligne: Ligne, etape: Lieu): Double =
  ligne.projeter(etape.latitude, etape.longitude, 0.0, ligne.longueur, ligne.longueur).second + ETAPE_DEPASSEE_M

suspend fun Virage.guider(voix: Voix, arriver: () -> Unit) {
  val relances = Relances()
  enRoute.collectLatest { route -> suivre(route, voix, relances, arriver) }
}

private suspend fun Virage.suivre(route: EnRoute?, voix: Voix, relances: Relances, arriver: () -> Unit) {
  retardS.value = 0
  parcouru = 0.0
  val trajet = route?.trajet
  suivie = null
  if (route == null || trajet == null || trajet.manoeuvres.isEmpty() || trajet.trace.size < 2) {
    guidage.value = null
    return
  }
  var arrive = false
  val guide = Guide(trajet)
  suivie = guide.ligne
  etapeRestante = route.etape
  var recalcul: Job? = null
  val oubli = route.etape?.let { oubliEtape(guide.ligne, it) } ?: Double.MAX_VALUE
  coroutineScope {
    positions.takeWhile { !arrive }.collect { position ->
      val (etape, consigne) = if (position.estimee) guide.estimer(position.speed.toDouble(), System.currentTimeMillis()) else guide.avancer(
        position.latitude, position.longitude, position.accuracy.toDouble(), position.speed.toDouble(), System.currentTimeMillis(),
        position.capUtile(),
      )
      parcouru = guide.parcouru
      if (etapeRestante?.let { ecart(Point.fromLngLat(it.longitude, it.latitude), Point.fromLngLat(position.longitude, position.latitude)) < ETAPE_M } == true || parcouru > oubli) {
        etapeRestante = null
      }
      if (guide.surLeTrajet) relances.revenir()
      guidage.value = etape.copy(rejoindre = relances.loin).avecRetard(retardS.value)
      arrive = etape.arrive
      consigne?.let { voix.dire(if (it.urgente) Parole.CONSIGNE else Parole.ANNONCE) { if (suivie === guide.ligne) it.redire() else null } }
      if (etape.horsRoute && !position.estimee && recalcul?.isActive != true && relances.demander(SystemClock.elapsedRealtime())) {
        recalcul = launch {
          val nouvelle = recalculer(route.copy(etape = etapeRestante), position) ?: return@launch
          relances.aboutir()
          enRoute.compareAndSet(route, nouvelle)
        }
      }
    }
    recalcul?.cancel()
  }
  delay(ADIEU_MS)
  arriver()
}

fun Guidage.avecRetard(secondes: Int) = copy(resteS = resteS + secondes, heure = heure + secondes / 60 * 60_000L)

fun Virage.surLaRoute(position: Location): Location {
  val ligne = suivie?.takeUnless { guidage.value?.horsRoute == true } ?: return position
  val imprecise = position.accuracy > IMPRECIS_M
  val cap = position.capUtile().takeUnless { imprecise }
  val (ecart, projete) = ligne.projeter(position.latitude, position.longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru, cap)
  if (ecart > ligne.tolerance(projete, position.accuracy.toDouble(), cap) || ligne.aContresens(projete, cap)) return position
  val lieu = if (imprecise) parcouru else projete
  val devant = (lieu + position.speed * RETARD_AFFICHAGE_S).coerceAtMost(ligne.longueur)
  val point = ligne.point(devant)
  return Location(position).apply {
    latitude = point.latitude()
    longitude = point.longitude()
    bearing = ligne.cap(devant).toFloat()
  }
}

fun Virage.suiteDuTrajet(vitesse: Float): List<Pair<Double, Double>> {
  val ligne = suivie ?: return emptyList()
  val etape = guidage.value?.takeUnless { it.horsRoute || it.arrive } ?: return emptyList()
  return suite(ligne, parcouru, etape.distanceM, horizon.voir(vitesse.toDouble()))
}

private suspend fun Virage.recalculer(route: EnRoute, position: Location): EnRoute? {
  val serveur = portee.async { tenter { demanderTrajets(position, route, ATTENTE_RECALCUL_MS, recalcul = true) }.valeur }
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
