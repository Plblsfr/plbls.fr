package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.flow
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
private const val IMMOBILE_M = 30.0
private const val ETAPE_M = 150.0
private const val ETAPE_DEPASSEE_M = 1000.0

class Relances {
  private var dernier = Long.MIN_VALUE / 2
  private var pause = PAUSE_RECALCUL_MS
  private var aboutie: Point? = null
  var enCours: Job? = null
  val loin get() = pause > PAUSE_RECALCUL_MS

  fun demander(maintenant: Long, ici: Point): Boolean {
    if (maintenant - dernier <= pause || aboutie?.let { ecart(it, ici) < IMMOBILE_M } == true) return false
    dernier = maintenant
    return true
  }

  fun aboutir(ici: Point) {
    aboutie = ici
    pause = (2 * pause).coerceAtMost(PAUSE_MAX_MS)
  }

  fun revenir() {
    aboutie = null
    pause = PAUSE_RECALCUL_MS
  }
}

fun oubliEtape(ligne: Ligne, etape: Lieu): Double =
  ligne.projeter(etape.latitude, etape.longitude, 0.0, ligne.longueur, ligne.longueur).second + ETAPE_DEPASSEE_M

suspend fun Virage.guider(voix: Voix, arriver: () -> Unit) = coroutineScope {
  val relances = Relances()
  enRoute.collectLatest { route -> suivre(route, voix, relances, this, arriver) }
}

private suspend fun Virage.suivre(route: EnRoute?, voix: Voix, relances: Relances, recalculs: CoroutineScope, arriver: () -> Unit) {
  circulation.suivre(route, System.currentTimeMillis())
  val trajet = route?.trajet
  suivie = null
  if (route == null || trajet == null || trajet.manoeuvres.isEmpty() || trajet.trace.size < 2) {
    guidage.value = null
    return
  }
  journal.noter(
    "trajet", "par" to if (trajet.duTelephone) "telephone" else "serveur", "km" to trajet.distanceM / 1000, "duree_s" to trajet.dureeS,
    "retard_s" to trajet.retardS, "fermeture" to trajet.fermeture, "bouchons_inconnus" to trajet.bouchonsInconnus,
  )
  if (reglages[Reglage.JOURNAL_POSITIONS]) journal.noterTrace(trajet)
  var arrive = false
  val guide = Guide(trajet)
  suivie = guide.ligne
  etapeRestante = route.etape
  var recalcul: Job? = null
  val oubli = route.etape?.let { oubliEtape(guide.ligne, it) } ?: Double.MAX_VALUE
  positions.takeWhile { !arrive }.collect { position ->
    val maintenant = System.currentTimeMillis()
    val (etape, consigne) = if (position.estimee) guide.estimer(position.speed.toDouble(), maintenant) else guide.avancer(
      position.latitude, position.longitude, position.accuracy.toDouble(), position.speed.toDouble(), maintenant,
      position.capUtile(),
    )
    parcouru = guide.parcouru
    if (reglages[Reglage.JOURNAL_POSITIONS]) {
      journal.noter(
        "position", "lat" to position.latitude, "lon" to position.longitude, "precision_m" to position.accuracy.toDouble(),
        "vitesse" to position.speed.toDouble(), "cap" to position.capUtile(), "estimee" to position.estimee, "maintenant" to maintenant,
        "parcouru" to parcouru.toInt(), "hors_route" to etape.horsRoute, "consigne" to consigne?.texte,
      )
    }
    if (etapeRestante?.let { ecart(Point.fromLngLat(it.longitude, it.latitude), Point.fromLngLat(position.longitude, position.latitude)) < ETAPE_M } == true || parcouru > oubli) {
      etapeRestante = null
    }
    if (guide.surLeTrajet) relances.revenir()
    guidage.value = etape.copy(rejoindre = relances.loin).avecRetard(circulation)
    arrive = etape.arrive
    consigne?.let { voix.dire(if (it.urgente) Parole.CONSIGNE else Parole.ANNONCE) { if (suivie === guide.ligne) redire(it) else null } }
    if (etape.horsRoute && !position.estimee && recalcul?.isActive != true && relances.demander(SystemClock.elapsedRealtime(), position.point())) {
      relances.enCours?.cancel()
      journal.noter("hors_route", "precision_m" to position.accuracy.toInt(), "kmh" to position.speed.kmh())
      recalcul = recalculs.launch { recalculer(route, position, relances) }
      relances.enCours = recalcul
    }
  }
  relances.enCours?.cancel()
  journal.noter("arrivee")
  delay(ADIEU_MS)
  arriver()
}

private fun Virage.redire(consigne: Consigne) = consigne.redire()?.also {
  journal.noter(
    "consigne", "urgente" to consigne.urgente, "m" to guidage.value?.distanceM, "kmh" to positions.replayCache.lastOrNull()?.speed?.kmh(),
  )
}

private fun Float.kmh() = (this * 3.6).roundToInt()

private fun Guidage.avecRetard(circulation: Circulation) = circulation.retardS.value.let { secondes ->
  copy(
    resteS = resteS + secondes, heure = heure + secondes / 60 * 60_000L,
    etape = etape?.run { copy(heure = heure + circulation.retardJusqua(metres) / 60 * 60_000L) },
  )
}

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

private fun Location.point(): Point = Point.fromLngLat(longitude, latitude)

private suspend fun Virage.recalculer(depart: EnRoute, position: Location, relances: Relances) {
  val route = depart.copy(etape = etapeRestante)
  val serveur = portee.async { journal.chronometrer("serveur") { tenter { demanderTrajets(position, route, ATTENTE_RECALCUL_MS, recalcul = true) }.valeur } }
  val telephone = portee.async(Dispatchers.IO) {
    journal.chronometrer("telephone") { secours.trajet(position, route)?.copy(genre = route.trajet?.genre ?: HORS_RESEAU, secouru = true) }
  }
  var posee = depart
  relais(serveur, telephone, PATIENCE_MS) { retrouver(it, route.trajet) }.collect { trajet ->
    when {
      posee === depart -> relances.aboutir(position.point())
      enRoute.value !== posee -> return@collect
      circulation.ligne?.memeRoute(0.0, trajet.trace) == true -> return@collect circulation.confirmer(trajet)
      !rejoint(trajet) -> return@collect
    }
    val nouvelle = route.copy(trajet = trajet, etape = etapeRestante)
    if (enRoute.compareAndSet(posee, nouvelle)) {
      if (posee === depart) statistiques.roulage?.recalculer()
      posee = nouvelle
    }
  }
}

private fun Virage.rejoint(trajet: Trajet): Boolean {
  if (guidage.value?.horsRoute == true) return true
  val ici = positions.replayCache.lastOrNull() ?: return false
  return Ligne(trajet.trace).passePar(ici.latitude, ici.longitude, ici.accuracy.toDouble(), ici.capUtile())
}

fun Ligne.passePar(latitude: Double, longitude: Double, precision: Double, cap: Int?): Boolean {
  val (ecart, lieu) = projeter(latitude, longitude, 0.0, AVANCE_M, 0.0, cap)
  return ecart <= tolerance(lieu, precision, cap) && !aContresens(lieu, cap)
}

fun <S : Any, T : Any> relais(serveur: Deferred<S?>, telephone: Deferred<T?>, patienceMs: Long, lire: (S) -> T): Flow<T> = flow {
  try {
    val rapide = withTimeoutOrNull(patienceMs) { serveur.await() }
    val secours = if (rapide == null) telephone.await() else null
    if (secours != null && (!serveur.isCompleted || serveur.await() == null)) emit(secours)
    serveur.await()?.let { emit(lire(it)) }
  } finally {
    serveur.cancel()
    telephone.cancel()
  }
}

suspend fun <S : Any, T : Any> auPlusVite(serveur: Deferred<S?>, telephone: Deferred<T?>, patienceMs: Long, lire: (S) -> T): T? =
  relais(serveur, telephone, patienceMs, lire).firstOrNull()
