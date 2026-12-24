package fr.plbls.virage

import android.location.Location
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.maplibre.geojson.Point

private const val PERIODE_MS = 120_000L
private const val REPRISE_MS = 30_000L
private const val HORIZON_M = 50_000.0
private const val AUTOUR = 0.2
private const val DEVANT_M = 800.0
private const val ANCIEN_MS = 6 * 60_000L

suspend fun Virage.surveiller(voix: Voix) = coroutineScope {
  launch {
    enRoute.collectLatest {
      circulation.suivre(it, System.currentTimeMillis())
      actualiser()
    }
  }
  val veille = Veille()
  enRoute.collectLatest { route ->
    circulation.suivre(route, System.currentTimeMillis())
    val ligne = circulation.ligne
    var lu: Bulletin? = null
    var reperees = emptyList<Reperee>()
    positions.collect { position ->
      val alertes = bulletin.value
      if (ligne == null) {
        reperees = reperer(alertes?.alertes.orEmpty(), devant(position))
      } else if (alertes != null && alertes.recu != lu?.recu) {
        lu = alertes
        reperees = withContext(Dispatchers.Default) { reperer(alertes.alertes, ligne) }
        circulation.lire(reperees, alertes)
      }
      val metres = if (ligne == null) 0.0 else parcouru
      circulation.avancer()
      val (prochaine, texte) = veille.avancer(reperees, metres, position.speed.toDouble(), System.currentTimeMillis())
      proche.value = prochaine.takeUnless { guidage.value?.horsRoute == true }
      if (texte != null && guidage.value?.horsRoute != true) voix.dire(texte)
    }
  }
}

private fun devant(position: Location): Ligne {
  val ici = Point.fromLngLat(position.longitude, position.latitude)
  return Ligne(listOf(ici, decaler(ici, position.bearing.toDouble(), DEVANT_M)))
}

private suspend fun Virage.actualiser() {
  var loin: List<Alerte>? = null
  while (true) {
    val position = positions.first()
    val trace = enRoute.value?.trajet?.trace?.takeIf { it.size > 1 }
    val ligne = trace?.let(::Ligne)
    val horizon = if (ligne == null) 0.0 else parcouru + HORIZON_M
    val cadre = ligne?.let { troncon(it, parcouru - 1000, horizon) } ?: cadre(listOf(Point.fromLngLat(position.longitude, position.latitude)), AUTOUR)
    val essai = tenter { demanderAlertes(session, cadre) }.valeur
    if (essai != null && loin == null && ligne != null) loin = tenter { alertesLointaines(session, ligne, parcouru + HORIZON_M) }.valeur
    val recu = essai?.let { completer(it, cadre, loin.orEmpty()).copy(horizonM = horizon) }
    bulletin.value = recu ?: bulletin.value?.copy(echec = true) ?: Bulletin(emptyList(), emptySet(), 0, echec = true)
    delay(if (recu != null) PERIODE_MS else REPRISE_MS)
  }
}

private fun alertesLointaines(session: Session, ligne: Ligne, debut: Double): List<Alerte> =
  generateSequence(debut) { it + HORIZON_M }.takeWhile { it < ligne.longueur }
    .flatMap { demanderAlertes(session, troncon(ligne, it, it + HORIZON_M), trafic = false).alertes }
    .distinctBy(Alerte::id).toList()

private fun troncon(ligne: Ligne, de: Double, a: Double) =
  cadre(ligne.points.filterIndexed { i, _ -> ligne.cumul[i] in de..a } + ligne.point(de.coerceAtLeast(0.0)) + ligne.point(a))

fun Virage.reserveAlertes(maintenant: Long = System.currentTimeMillis()): String? {
  val trajet = getString(R.string.trajet_du_telephone).takeUnless { circulation.confirmee }
  return listOfNotNull(trajet, bulletin.value?.let { reserve(it, maintenant) }).joinToString(" · ").ifEmpty { null }
}

private fun Virage.reserve(recu: Bulletin, maintenant: Long): String? {
  val age = maintenant - recu.recu
  return when {
    recu.recu == 0L -> getString(R.string.alertes_absentes)
    age > ANCIEN_MS -> getString(R.string.alertes_anciennes, (age / 60_000).toInt())
    recu.manquantes.isNotEmpty() -> getString(R.string.alertes_partielles)
    else -> null
  }
}
