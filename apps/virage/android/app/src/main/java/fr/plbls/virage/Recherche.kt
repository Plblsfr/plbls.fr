package fr.plbls.virage

import android.location.Location
import java.io.IOException
import java.text.Normalizer
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import org.json.JSONException
import org.json.JSONObject
import org.maplibre.geojson.Point

private const val ETABLISSEMENTS = "https://photon.komoot.io/api"
private const val ATTENTE_ETABLISSEMENTS_MS = 3_000
private const val ESSAIS = 2
private const val LIEUX_MAX = 8
private const val DOUBLON_M = 300
private val PALIERS_KM = listOf(30, 100, null)
private val NUMERO = Regex("^\\d{1,4}(?=\\s|,|bis|ter)")
private val VERS = Regex("\\s[àa]\\s", RegexOption.IGNORE_CASE)
private val ACCENTS = Regex("\\p{M}+")
private val SEPARATEURS = Regex("[^a-z0-9]+")
private val VIDES = setOf("a", "au", "aux", "d", "de", "des", "du", "en", "l", "la", "le", "les")
private val ABREGES = mapOf("st" to "saint", "ste" to "sainte", "bd" to "boulevard")
private val ECARTES = listOf(
  "highway", "public_transport", "place", "boundary", "landuse", "emergency", "information", "railway:platform", "railway:stop",
  "railway:tram_stop", "shop:gas", "amenity:charging_station", "amenity:bicycle_rental", "amenity:bicycle_parking",
).map { "osm_tag" to "!$it" }.toTypedArray()

data class Trouve(val lieu: Lieu, val ville: String, val commune: Boolean = false)

@Volatile private var dernierDepartement: Pair<List<Pair<String, String>>, String>? = null

@Throws(IOException::class)
fun chercherLieux(texte: String, pres: Location?): List<Lieu> {
  val ici = pres?.let { Point.fromLngLat(it.longitude, it.latitude) }
  val numero = NUMERO.find(texte)?.value
  var disponible = true
  fun etablissements(rayonKm: Int?): List<Trouve>? {
    if (numero != null) return emptyList()
    repeat(ESSAIS) {
      if (disponible) runCatching { return chercherEtablissements(texte, ici, rayonKm) }.onFailure { if (it !is IOException && it !is JSONException) throw it }
    }
    disponible = false
    return null
  }
  val paliers = if (ici == null) listOf(null) else PALIERS_KM
  return runBlocking(Dispatchers.IO) {
    val proches = async { if (ici == null) emptyList() else departement(ici)?.let { geocoder(texte, numero, ici, "depcode" to it) }.orEmpty() }
    val partout = async { geocoder(texte, numero, ici) }
    val premiers = etablissements(paliers.first())
    elargir(texte, ici, proches.await() + partout.await(), paliers) { if (it == paliers.first()) premiers else etablissements(it) }
  }
}

@Throws(IOException::class)
fun elargir(texte: String, ici: Point?, adresses: List<Trouve>, paliers: List<Int?>, etablissements: (Int?) -> List<Trouve>?): List<Lieu> {
  val voulu = mots(texte)
  val cles = mots(texte.replace(NUMERO, "")).filterNot(VIDES::contains)
  fun situer(trouve: Trouve) = trouve.copy(
    lieu = trouve.lieu.run { copy(distanceM = ici?.let { ecart(it, Point.fromLngLat(longitude, latitude)).roundToInt() }) },
  )
  var repli = emptyList<Trouve>()
  var panne = false
  for (rayonKm in paliers) {
    val recus = etablissements(rayonKm).also { if (it == null) panne = true }.orEmpty()
    if (repli.isEmpty()) repli = recus
    val trouves = (recus + adresses).filter { it.repondA(cles) }.map(::situer)
    val communes = trouves.filter { it.commune && mots(it.lieu.nom) == voulu }
    val proches = trouves.filter { rayonKm == null || (it.lieu.distanceM ?: 0) <= rayonKm * 1000 }
    if (communes.isEmpty() && proches.isEmpty()) continue
    val precis = trouves.filterNot { trouve -> cles.all { commence(mots(trouve.lieu.nom), it) } }
    if (panne && rayonKm != paliers.first() && communes.isEmpty() && precis.isEmpty()) break
    return sansDoublons(communes + proches + precis)
      .sortedWith(compareBy({ it !in communes }, { rayonKm == null && mots(it.lieu.nom) - VIDES != cles }, { it.lieu.distanceM ?: 0 }))
      .map { it.lieu }.take(LIEUX_MAX)
  }
  if (panne) throw IOException("établissements injoignables")
  return sansDoublons((repli + adresses).map(::situer)).map { it.lieu }.take(LIEUX_MAX)
}

private fun Trouve.repondA(cles: List<String>): Boolean {
  val nom = mots(lieu.nom)
  return cles.any { commence(nom, it) } && cles.all { commence(nom + mots(ville), it) }
}

private fun commence(mots: List<String>, cle: String) = mots.any { it.startsWith(cle) || ABREGES[cle]?.let(it::startsWith) == true }

private fun mots(texte: String) =
  Normalizer.normalize(texte.lowercase(Locale.ROOT), Normalizer.Form.NFD).replace(ACCENTS, "").split(SEPARATEURS).filter(String::isNotEmpty)

private fun sansDoublons(trouves: List<Trouve>) = trouves.fold(emptyList<Trouve>()) { gardes, trouve ->
  if (gardes.any { it.lieu.doublonDe(trouve.lieu) }) gardes else gardes + trouve
}

private fun Lieu.doublonDe(autre: Lieu) = mots(nom) == mots(autre.nom) &&
  ecart(Point.fromLngLat(longitude, latitude), Point.fromLngLat(autre.longitude, autre.latitude)) < DOUBLON_M

private fun departement(ici: Point): String? {
  val zone = zone(ici)
  dernierDepartement?.let { (ou, code) -> if (ou == zone) return code }
  val reponse = try {
    requete("$GEOCODAGE/reverse?" + formulaire(*zone.toTypedArray(), "index" to "address", "limit" to "1"))
  } catch (_: IOException) {
    return null
  }
  if (reponse.statut != 200) return null
  val code = JSONObject(reponse.corps).optJSONArray("features").objets().firstOrNull()?.optJSONObject("properties")
    ?.optString("context")?.substringBefore(",")?.takeIf(String::isNotEmpty) ?: return null
  dernierDepartement = zone to code
  return code
}

private fun zone(ici: Point) = listOf("lat" to approche(ici.latitude()), "lon" to approche(ici.longitude()))

@Throws(IOException::class)
private fun geocoder(texte: String, numero: String?, ici: Point?, vararg filtre: Pair<String, String>): List<Trouve> {
  val reponse = requete(
    "$GEOCODAGE/search?" + formulaire(
      "q" to texte, "index" to "address,poi", "autocomplete" to "1", "limit" to "10", *ici?.let(::zone).orEmpty().toTypedArray(), *filtre,
    ),
  )
  if (reponse.statut != 200) throw IOException("géocodage ${reponse.statut}")
  return lireTrouves(JSONObject(reponse.corps), numero)
}

@Throws(IOException::class)
private fun chercherEtablissements(texte: String, ici: Point?, rayonKm: Int?): List<Trouve> {
  val reponse = requete(
    "$ETABLISSEMENTS?" + formulaire(
      "q" to texte.replace(VERS, " "), "lang" to "fr", "countrycode" to "FR", "limit" to "20", *ECARTES,
      *ici?.let(::zone).orEmpty().toTypedArray(),
      *(if (ici == null || rayonKm == null) emptyArray() else arrayOf("bbox" to cadre(ici, rayonKm))),
    ),
    attenteMs = ATTENTE_ETABLISSEMENTS_MS,
  )
  if (reponse.statut != 200) throw IOException("établissements ${reponse.statut}")
  return lireEtablissements(JSONObject(reponse.corps))
}

fun cadre(ici: Point, rayonKm: Int): String {
  val nord = rayonKm * 1000 / METRES_PAR_DEGRE
  val est = nord / cos(ici.latitude() * PI / 180)
  return listOf(ici.longitude() - est, ici.latitude() - nord, ici.longitude() + est, ici.latitude() + nord).joinToString(",", transform = ::approche)
}

fun lireEtablissements(reponse: JSONObject): List<Trouve> = reponse.optJSONArray("features").objets().mapNotNull { element ->
  val point = element.optJSONObject("geometry")?.optJSONArray("coordinates") ?: return@mapNotNull null
  val p = element.optJSONObject("properties") ?: return@mapNotNull null
  val (longitude, latitude) = point.optDouble(0) to point.optDouble(1)
  val gare = p.optString("osm_value") == "train_station" && !p.optString("name").contains("gare", ignoreCase = true)
  val nom = if (gare) "Gare ${p.optString("name")}".trim() else p.optString("name")
  if (nom.isEmpty() || latitude.isNaN() || longitude.isNaN()) return@mapNotNull null
  val ville = "${p.optString("postcode")} ${p.optString("city")}".trim()
  val rue = "${p.optString("housenumber")} ${p.optString("street")}".trim()
  (p.optString("osm_value") == "fuel") to Trouve(Lieu(nom, listOf(rue, ville).filter(String::isNotEmpty).joinToString(", "), latitude, longitude), ville)
}.sortedBy { it.first }.map { it.second }
