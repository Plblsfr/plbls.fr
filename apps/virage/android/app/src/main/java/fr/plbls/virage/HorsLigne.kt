package fr.plbls.virage

import android.content.res.AssetManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.android.offline.OfflineGeometryRegionDefinition
import org.maplibre.android.offline.OfflineManager
import org.maplibre.android.offline.OfflineRegion
import org.maplibre.geojson.LineString
import org.maplibre.geojson.MultiLineString
import org.maplibre.geojson.Point

private const val STYLE = "https://virage.invalid/couloir.json"
private const val ZOOM = 14.0
private const val COULOIR_M = 600.0
private const val PAS_COULOIR_M = 300.0
private const val CACHE_OCTETS = 200L shl 20
private const val RELECTURE_RESEAU_MS = 5_000L

fun Virage.telechargeable() = !reglages[Reglage.WIFI_SEUL] || !getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered

fun Virage.enLigne() = getSystemService(ConnectivityManager::class.java)
  .run { getNetworkCapabilities(activeNetwork)?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true }

fun Virage.telechargement(): Flow<Boolean> = flow {
  while (true) {
    emit(telechargeable())
    delay(RELECTURE_RESEAU_MS)
  }
}.distinctUntilChanged()

suspend fun Virage.garderLaCarte() {
  val manager = OfflineManager.getInstance(this)
  manager.setMaximumAmbientCacheSize(CACHE_OCTETS, null)
  enRoute.filterNotNull().map { Triple(it.arrivee, it.etape, it.trajet?.genre) to it.trajet?.trace.orEmpty() }
    .distinctUntilChanged { a, b -> a.first == b.first }
    .collectLatest { (_, trace) -> if (trace.size > 1) garderCouloir(manager, trace) }
}

private suspend fun Virage.garderCouloir(manager: OfflineManager, trace: List<Point>) {
  val region = MutableStateFlow<OfflineRegion?>(null)
  manager.putResourceWithUrl(STYLE, styleDuCouloir(assets).toByteArray(), 0, 0, null, false)
  val zone = OfflineGeometryRegionDefinition(STYLE, couloir(Ligne(trace)), ZOOM, ZOOM, 1f)
  manager.listOfflineRegions(
    object : OfflineManager.ListOfflineRegionsCallback {
      override fun onList(offlineRegions: Array<OfflineRegion>?) {
        offlineRegions?.forEach { it.delete(Oubli) }
        manager.createOfflineRegion(zone, ByteArray(0), Creation(region))
      }

      override fun onError(error: String) = Unit
    },
  )
  try {
    combine(region.filterNotNull(), telechargement(), ::Pair).collect { (couloir, permis) ->
      couloir.setDownloadState(if (permis) OfflineRegion.STATE_ACTIVE else OfflineRegion.STATE_INACTIVE)
    }
  } finally {
    if (reglages[Reglage.WIFI_SEUL]) region.value?.setDownloadState(OfflineRegion.STATE_INACTIVE)
  }
}

private object Oubli : OfflineRegion.OfflineRegionDeleteCallback {
  override fun onDelete() = Unit

  override fun onError(error: String) = Unit
}

private class Creation(private val region: MutableStateFlow<OfflineRegion?>) : OfflineManager.CreateOfflineRegionCallback {
  override fun onCreate(offlineRegion: OfflineRegion) {
    region.value = offlineRegion
  }

  override fun onError(error: String) = Unit
}

private fun styleDuCouloir(assets: AssetManager): String {
  val sources = JSONObject(assets.open("virage-jour.json").bufferedReader().use { it.readText() }).getJSONObject("sources")
  val source = sources.keys().next()
  val couche = JSONObject().put("id", "couloir").put("type", "line").put("source", source).put("source-layer", "routier_route")
  return JSONObject().put("version", 8).put("sources", sources).put("layers", JSONArray(listOf(couche))).toString()
}

fun couloir(ligne: Ligne): MultiLineString {
  val pas = (ligne.longueur / PAS_COULOIR_M).toInt() + 1
  val lieux = (0..pas).map { ligne.longueur * it / pas }.map { ligne.point(it) to ligne.cap(it) }
  return MultiLineString.fromLineStrings(
    listOf(-COULOIR_M, 0.0, COULOIR_M).map { ecart -> LineString.fromLngLats(lieux.map { (point, cap) -> decaler(point, cap + 90, ecart) }) },
  )
}
