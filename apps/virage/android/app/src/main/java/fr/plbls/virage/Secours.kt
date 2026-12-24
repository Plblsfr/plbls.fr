package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import com.valhalla.valhalla.Valhalla
import com.valhalla.valhalla.ValhallaException
import java.io.File
import java.io.IOException
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

const val HORS_RESEAU = "hors_reseau"
private const val EN_COURS = ".en-cours"
private const val REPRISE_MS = 60_000L
private const val PATIENCE_DEPART_MS = 8_000L
private const val MARGE_M = 3000.0
private const val PAS_M = 1000.0
private const val DEVANT_M = 10_000.0
private const val PLACE_OCTETS = 1L shl 30
private const val CACHE_OCTETS = 128 shl 20
private const val TRACE_MAX_M = 2_000_000
private const val TRACE_MAX_POINTS = 200_000
private val COTES = listOf(4.0, 1.0, 0.25)
private val CHIFFRES = listOf(6, 6, 9)

data class Tuile(val niveau: Int, val numero: Int) {
  val chemin get() = "$niveau/" + String.format(Locale.ROOT, "%0${CHIFFRES[niveau]}d", numero).chunked(3).joinToString("/") + ".gph"
}

fun tuiles(points: List<Point>, marge: Double = MARGE_M): Set<Tuile> = points.flatMapTo(mutableSetOf()) { p ->
  val nord = marge / METRES_PAR_DEGRE
  val est = nord / cos(p.latitude() * PI / 180)
  COTES.flatMapIndexed { niveau, cote ->
    val lignes = floor((p.latitude() - nord + 90) / cote).toInt()..floor((p.latitude() + nord + 90) / cote).toInt()
    val colonnes = floor((p.longitude() - est + 180) / cote).toInt()..floor((p.longitude() + est + 180) / cote).toInt()
    lignes.flatMap { ligne -> colonnes.map { Tuile(niveau, ligne * (360 / cote).toInt() + it) } }
  }
}

fun tuilesDuTrajet(trace: List<Point>): Set<Tuile> {
  val ligne = Ligne(trace)
  return tuiles((0..(ligne.longueur / PAS_M).toInt()).map { ligne.point(it * PAS_M) } + trace.last())
}

class CarteGardee(private val racine: File, private val remplacer: (() -> Unit) -> Unit) {
  private val absentes = mutableSetOf<Tuile>()

  fun active() = racine.listFiles()?.firstOrNull { it.isDirectory && !it.name.endsWith(EN_COURS) }

  @Synchronized
  @Throws(IOException::class, Refus::class, NonConnecte::class)
  fun completer(voulues: Set<Tuile>, lireVersion: () -> String, recevoir: (String, Tuile, File) -> Boolean) {
    val version = lireVersion()
    if (version.isEmpty() || !version.all(Char::isDigit)) throw Refus(R.string.service_indisponible)
    val dossier = File(racine, version)
    if (!dossier.isDirectory) absentes.clear()
    val recue = if (dossier.isDirectory || active() == null) dossier else File(racine, version + EN_COURS)
    var nouvelle = false
    (voulues - absentes).forEach { tuile ->
      val fichier = File(recue, tuile.chemin)
      if (fichier.exists()) {
        fichier.setLastModified(System.currentTimeMillis())
      } else if (recevoir(version, tuile, fichier)) {
        nouvelle = true
      } else {
        absentes += tuile
      }
    }
    if (recue != dossier && lireVersion() != version) throw IOException("carte routière remplacée pendant le téléchargement")
    if (nouvelle || (recue != dossier && recue.isDirectory)) {
      remplacer { basculer(recue, dossier) }
      elaguer(dossier, voulues.mapTo(mutableSetOf()) { File(dossier, it.chemin) })
    }
  }

  private fun basculer(recue: File, dossier: File) {
    if (recue != dossier && !recue.renameTo(dossier)) throw IOException("carte routière non enregistrée")
    racine.listFiles().orEmpty().filter { it.isDirectory && it != dossier }.forEach(File::deleteRecursively)
  }

  private fun elaguer(dossier: File, gardees: Set<File>) {
    val fichiers = dossier.walk().filter(File::isFile).sortedBy(File::lastModified).toList()
    var trop = fichiers.sumOf(File::length) - PLACE_OCTETS
    fichiers.filterNot(gardees::contains).forEach {
      if (trop > 0) {
        trop -= it.length()
        it.delete()
      }
    }
  }
}

class Secours(private val racine: File) {
  private var moteur: Valhalla? = null
  private val carte = CarteGardee(racine, ::remplacer)

  @Synchronized
  private fun remplacer(bascule: () -> Unit) {
    moteur?.close()
    moteur = null
    bascule()
  }

  @Throws(IOException::class, Refus::class, NonConnecte::class)
  fun completer(session: Session, voulues: Set<Tuile>, permis: () -> Boolean) = carte.completer(
    voulues,
    { lireEscale(session, "carte-routiere").getString("version") },
    { version, tuile, fichier ->
      if (!permis()) throw IOException("téléchargement réservé au Wi-Fi")
      recevoirEscale(session, "carte-routiere/$version/${tuile.niveau}/${tuile.numero}", fichier)
    },
  )

  private fun ouvrir(): Valhalla? {
    moteur?.let { return it }
    val dossier = carte.active() ?: return null
    val reglages = JSONObject(Valhalla::class.java.getResource("/com/valhalla/valhalla/default.json")!!.readText())
    reglages.getJSONObject("mjolnir").put("tile_dir", dossier.path).put("max_cache_size", CACHE_OCTETS)
    reglages.getJSONObject("loki").put("use_connectivity", false)
    reglages.getJSONObject("service_limits").getJSONObject("trace").put("max_distance", TRACE_MAX_M).put("max_shape", TRACE_MAX_POINTS)
    val fichier = File(racine, "valhalla.json").apply { writeText(reglages.toString()) }
    return Valhalla(fichier.path).also { moteur = it }
  }

  @Synchronized
  private fun demander(action: (Valhalla) -> String): JSONObject? = try {
    ouvrir()?.let(action)?.let(::JSONObject)
  } catch (_: ValhallaException) {
    null
  } catch (_: JSONException) {
    null
  } catch (_: IOException) {
    null
  }

  fun trajet(position: Location, route: EnRoute): Trajet? {
    val reponse = demander { it.routeRaw(demandeItineraire(position, route).toString()) } ?: return null
    val trajet = lireItineraire(reponse) ?: return null
    return trajet.copy(limites = limites(trajet.trace))
  }

  private fun limites(trace: List<Point>): List<Pair<Int, Limite>> {
    val demande = demandeAttributs("edge_walk", "edge.begin_shape_index").put("encoded_polyline", PolylineUtils.encode(trace, 6))
    return demander { it.traceAttributesRaw(demande.toString()) }?.optJSONArray("edges").objets()
      .map { it.optInt("begin_shape_index").coerceIn(0, trace.lastIndex) to lireLimite(it) }
      .fold(mutableListOf()) { liste, l -> liste.apply { if (lastOrNull()?.second != l.second) add(l) } }
  }

  fun ici(suivies: List<Point>): Ici? {
    val points = (if (suivies.size == 1) suivies + suivies else suivies).map { JSONObject().put("lat", it.latitude()).put("lon", it.longitude()) }
    val demande = demandeAttributs("map_snap", "edge.names").put("shape", JSONArray(points))
    return demander { it.traceAttributesRaw(demande.toString()) }?.optJSONArray("edges").objets().lastOrNull()
      ?.let { Ici(lireLimite(it), it.optJSONArray("names")?.optString(0).orEmpty()) }
  }
}

private fun demandeAttributs(methode: String, vararg attributs: String) = JSONObject()
  .put("costing", "auto").put("shape_match", methode)
  .put(
    "filters",
    JSONObject().put("action", "include").put("attributes", JSONArray(listOf("edge.speed_limit", "edge.traversability", *attributs))),
  )

fun lireLimite(arete: JSONObject) =
  Limite(arete.optInt("speed_limit").takeIf { it in LIMITES_KMH }, arete.optString("traversability") == "both")

private fun demandeItineraire(position: Location, route: EnRoute): JSONObject {
  fun lieu(latitude: Double, longitude: Double) = JSONObject().put("lat", latitude).put("lon", longitude).put("type", "break")
  val lieux = listOfNotNull(
    lieu(position.latitude, position.longitude).putOpt("heading", position.capUtile()),
    route.etape?.let { lieu(it.latitude, it.longitude) },
    lieu(route.arrivee.latitude, route.arrivee.longitude),
  )
  val options = JSONObject().put("use_tolls", if (route.eviterPeages) 0.0 else 0.5).put("exclude_tolls", route.eviterPeages)
    .put("use_highways", if (route.eviterAutoroutes) 0.0 else 1.0).put("use_ferry", if (route.eviterFerries) 0.0 else 0.5)
  return JSONObject().put("locations", JSONArray(lieux)).put("costing", "auto")
    .put("costing_options", JSONObject().put("auto", options)).put("units", "kilometers").put("language", "fr-FR").put("turn_lanes", true)
}

fun lireItineraire(reponse: JSONObject): Trajet? {
  val trajet = reponse.optJSONObject("trip") ?: return null
  val trace = mutableListOf<Point>()
  val manoeuvres = trajet.optJSONArray("legs").objets().flatMap { troncon ->
    val decalage = (trace.size - 1).coerceAtLeast(0)
    trace += PolylineUtils.decode(troncon.getString("shape"), 6).drop(if (trace.isEmpty()) 0 else 1)
    troncon.optJSONArray("maneuvers").objets().map { lireManoeuvre(traduire(it, decalage), trace.lastIndex) }
  }
  if (trace.size < 2 || manoeuvres.isEmpty()) return null
  val resume = trajet.getJSONObject("summary")
  return Trajet(
    HORS_RESEAU, trace, (resume.getDouble("length") * 1000).roundToInt(), resume.getDouble("time").roundToInt(),
    emptyList(), 0, false, 0, decrire(manoeuvres, trace),
  )
}

private fun traduire(manoeuvre: JSONObject, decalage: Int) = JSONObject()
  .put("type", manoeuvre.optInt("type"))
  .put("debut", decalage + manoeuvre.optInt("begin_shape_index"))
  .put("duree_s", manoeuvre.optDouble("time", 0.0))
  .put("sortie", manoeuvre.optInt("roundabout_exit_count"))
  .putOpt("rue", manoeuvre.optJSONArray("street_names")?.optString(0))
  .put("numero", manoeuvre.optJSONObject("sign")?.optJSONArray("exit_number_elements").objets().joinToString("/") { it.optString("text") })
  .put("panneau", manoeuvre.optJSONObject("sign")?.optJSONArray("exit_toward_elements").objets().take(2).joinToString { it.optString("text") })
  .put("voies", JSONArray(manoeuvre.optJSONArray("lanes").objets().map { JSONArray(listOf(it.optInt("directions"), it.optInt("active"))) }))
  .put("texte", manoeuvre.optString("instruction"))
  .put("alerte", manoeuvre.optString("verbal_transition_alert_instruction"))
  .put("avant", manoeuvre.optString("verbal_pre_transition_instruction"))
  .put("apres", manoeuvre.optString("verbal_post_transition_instruction"))

suspend fun Virage.trajets(route: EnRoute): Essai<List<Trajet>> {
  val position = positionFraiche() ?: return Essai(raison = R.string.position_attendue)
  return departager(
    portee.async { tenter { demanderTrajets(position, route) } },
    portee.async(Dispatchers.IO, CoroutineStart.LAZY) { secours.trajet(position, route) },
    PATIENCE_DEPART_MS,
  )
}

suspend fun departager(serveur: Deferred<Essai<List<Trajet>>>, telephone: Deferred<Trajet?>, patienceMs: Long): Essai<List<Trajet>> = try {
  val premier = withTimeoutOrNull(patienceMs) { serveur.await() } ?: select {
    serveur.onAwait { it }
    telephone.onAwait { trajet -> trajet?.let { Essai(listOf(it)) } }
  } ?: serveur.await()
  if (premier.raison != R.string.sans_reseau && premier.raison != R.string.service_indisponible) premier
  else telephone.await()?.let { Essai(listOf(it)) } ?: premier
} finally {
  serveur.cancel()
  telephone.cancel()
}

private suspend fun Virage.garder(voulues: Set<Tuile>): Boolean {
  val debut = SystemClock.elapsedRealtime()
  val raison = tenter { secours.completer(session, voulues, ::telechargeable) }.raison
  journal.noter(
    "routes_gardees", "tuiles" to voulues.size, "ms" to SystemClock.elapsedRealtime() - debut, "echec" to raison?.let(resources::getResourceEntryName),
  )
  return raison == null
}

suspend fun Virage.garderLesRoutes() = enRoute.collectLatest { route ->
  val trace = route?.trajet?.trace?.takeIf { it.size > 1 }
  if (trace != null) {
    val voulues = withContext(Dispatchers.Default) { tuilesDuTrajet(trace) }
    while (true) {
      telechargement().first { it }
      if (garder(voulues)) break
      delay(REPRISE_MS)
    }
    return@collectLatest
  }
  var gardees = emptySet<Tuile>()
  positions.conflate().collect { position ->
    val ici = Point.fromLngLat(position.longitude, position.latitude)
    val voulues = tuiles(listOf(ici, decaler(ici, position.bearing.toDouble(), DEVANT_M)))
    if (gardees.containsAll(voulues) || !telechargeable()) return@collect
    if (garder(voulues)) gardees = voulues else delay(REPRISE_MS)
  }
}
