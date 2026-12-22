package fr.plbls.virage

import android.location.Location
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.maplibre.geojson.Point

private const val PERIODE_MS = 120_000L
private const val REPRISE_MS = 30_000L
private const val HORIZON_M = 50_000.0
private const val AUTOUR = 0.2
private const val DEVANT_M = 800.0
private const val ANCIEN_MS = 6 * 60_000L

suspend fun Virage.surveiller(voix: Voix) = coroutineScope {
  launch { enRoute.collectLatest { actualiser() } }
  val veille = Veille()
  enRoute.collectLatest { route ->
    val ligne = route?.trajet?.trace?.takeIf { it.size > 1 }?.let(::Ligne)
    var lu: Bulletin? = null
    var reperees = emptyList<Reperee>()
    positions.collect { position ->
      val alertes = bulletin.value
      if (ligne == null) {
        reperees = reperer(alertes?.alertes.orEmpty(), devant(position))
      } else if (alertes?.recu != lu?.recu) {
        lu = alertes
        reperees = withContext(Dispatchers.Default) { reperer(alertes?.alertes.orEmpty(), ligne) }
      }
      val metres = if (ligne == null) 0.0 else parcouru
      retardS.value = if (ligne == null) 0 else reperees.filter { it.debut > metres }.sumOf { it.alerte.retardS }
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
  while (true) {
    val position = positions.first()
    val trace = enRoute.value?.trajet?.trace?.takeIf { it.size > 1 }
    val cadre = trace?.let(::Ligne)?.let { ligne ->
      cadre(ligne.points.filterIndexed { i, _ -> ligne.cumul[i] in parcouru - 1000..parcouru + HORIZON_M } + ligne.point(parcouru))
    } ?: cadre(listOf(Point.fromLngLat(position.longitude, position.latitude)), AUTOUR)
    val recu = try {
      withContext(Dispatchers.IO) { demanderAlertes(session, cadre) }
    } catch (_: IOException) {
      null
    } catch (_: JSONException) {
      null
    } catch (_: Refus) {
      null
    } catch (_: NonConnecte) {
      null
    }
    bulletin.value = recu ?: bulletin.value?.copy(echec = true) ?: Bulletin(emptyList(), emptySet(), 0, echec = true)
    delay(if (recu != null) PERIODE_MS else REPRISE_MS)
  }
}

fun Virage.reserveAlertes(maintenant: Long = System.currentTimeMillis()): String? {
  val recu = bulletin.value ?: return null
  val age = maintenant - recu.recu
  return when {
    recu.recu == 0L -> getString(R.string.alertes_absentes)
    age > ANCIEN_MS -> getString(R.string.alertes_anciennes, (age / 60_000).toInt())
    recu.manquantes.isNotEmpty() -> getString(R.string.alertes_partielles)
    else -> null
  }
}
