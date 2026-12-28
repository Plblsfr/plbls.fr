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
private const val PANNE_MS = 60_000L
private const val HALTE_MS = 2 * 60_000L

class Panne {
  private var depuis: Long? = null
  private var dite = false

  fun avancer(enPanne: Boolean, maintenant: Long): Int? {
    if (!enPanne) {
      depuis = null
      return R.string.alertes_revenues_voix.takeIf { dite }.also { dite = false }
    }
    val debut = depuis ?: maintenant.also { depuis = it }
    if (dite || maintenant - debut < PANNE_MS) return null
    dite = true
    return R.string.alertes_perdues_voix
  }
}

suspend fun Virage.surveiller(voix: Voix) = coroutineScope {
  launch {
    enRoute.collectLatest {
      circulation.suivre(it, System.currentTimeMillis())
      actualiser()
    }
  }
  val veille = Veille()
  val panne = Panne()
  enRoute.collectLatest { route ->
    circulation.suivre(route, System.currentTimeMillis())
    val ligne = circulation.ligne
    var lu: Bulletin? = null
    var reperees = emptyList<Reperee>()
    positions.collect { position ->
      if (position.speed >= ARRET_VITESSE) dernierRoulement = System.currentTimeMillis()
      val alertes = bulletin.value
      if (ligne == null) {
        val devant = devant(position)
        reperees = reperer(alertes?.alertes.orEmpty(), devant)
        contraires.value = contraires.value + zonesContraires(alertes?.alertes.orEmpty(), devant) - reperees.map { it.alerte.id }.toSet()
      } else if (alertes != null && alertes.recu != lu?.recu) {
        lu = alertes
        reperees = withContext(Dispatchers.Default) { reperer(alertes.alertes, ligne) }
        contraires.value = withContext(Dispatchers.Default) { zonesContraires(alertes.alertes, ligne) }
        circulation.lire(reperees, alertes)
      }
      val metres = if (ligne == null) 0.0 else parcouru
      circulation.avancer()
      val (prochaine, texte) = veille.avancer(reperees, metres, position.speed.toDouble(), System.currentTimeMillis())
      proche.value = prochaine.takeUnless { guidage.value?.horsRoute == true }
      if (texte != null && guidage.value?.horsRoute != true) voix.dire(texte)
      val maintenant = System.currentTimeMillis()
      panne.avancer(alertes?.enPanne(maintenant) == true, maintenant)?.let { voix.dire(getString(it)) }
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

fun Virage.alertesVisibles() = bulletin.value?.alertes.orEmpty().filterNot { it.id in contraires.value }

fun Bulletin.enPanne(maintenant: Long) = maintenant - recu > ANCIEN_MS

fun roule(dernierRoulement: Long, maintenant: Long) = maintenant - dernierRoulement < HALTE_MS

fun Virage.alertesPerdues(maintenant: Long = System.currentTimeMillis()): String? = bulletin.value?.takeIf { it.enPanne(maintenant) && !roule(dernierRoulement, maintenant) }?.let {
  if (it.recu == 0L) getString(R.string.alertes_absentes) else getString(R.string.alertes_anciennes, ((maintenant - it.recu) / 60_000).toInt())
}

fun Virage.alertesReduites(): String? = when {
  roule(dernierRoulement, System.currentTimeMillis()) -> null
  !circulation.confirmee -> getString(R.string.bouchons_inconnus)
  bulletin.value?.manquantes.orEmpty().isNotEmpty() -> getString(R.string.alertes_partielles)
  else -> null
}
