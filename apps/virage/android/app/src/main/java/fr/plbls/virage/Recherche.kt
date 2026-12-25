package fr.plbls.virage

import android.location.Location
import java.io.IOException
import java.text.Normalizer
import java.util.Locale
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.json.JSONException
import org.json.JSONObject
import org.maplibre.geojson.Point

private const val ATTENTE_RECHERCHE_MS = 6_000
private const val LIEUX_MAX = 8
private const val DOUBLON_M = 300
private val PALIERS_KM = listOf(30, 100, null)
private val NUMERO = Regex("^\\d{1,4}(?=\\s|,|bis|ter)")
private val ADRESSE = Regex(
  "^\\d{1,4}(\\s*(bis|ter|quater)|[\\s,]+(rue|r|ruelle|avenue|ave|av|boulevard|bld|bd|place|pl|chemin|ch|all[ée]e|all|impasse|imp|route|rte|quai|cours|square|sentier|" +
    "passage|r[ée]sidence|lotissement|venelle|faubourg|esplanade|mont[ée]e|traverse|hameau|grande?[\\s-]rue))(?=\\W|$)",
  RegexOption.IGNORE_CASE,
)
private val VERS = Regex("(?<!^\\d{1,4})\\s[àa]\\s", RegexOption.IGNORE_CASE)
private val ACCENTS = Regex("\\p{M}+")
private val SEPARATEURS = Regex("[^a-z0-9]+")
private val VIDES = setOf("a", "au", "aux", "d", "de", "des", "du", "en", "l", "la", "le", "les")
private val COMMERCES = setOf("bakery", "bar", "cafe", "cinema", "fast_food", "hotel", "marketplace", "pharmacy", "pub", "restaurant")
private val ABREGES = mapOf("st" to "saint", "ste" to "sainte", "bd" to "boulevard")

data class Trouve(val lieu: Lieu, val ville: String, val commune: Boolean = false)

@Volatile private var dernierDepartement: Pair<List<Pair<String, String>>, String>? = null

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun chercherLieux(session: Session, texte: String, pres: Location?): List<Lieu> {
  val ici = pres?.let { Point.fromLngLat(it.longitude, it.latitude) }
  val numero = NUMERO.find(texte)?.value
  return croiser(
    texte, ici,
    proches = { if (ici == null) emptyList() else departement(ici)?.let { geocoder(texte, numero, ici, "depcode" to it) }.orEmpty() },
    partout = { geocoder(texte, numero, ici) },
  ) { chercherEtablissements(session, texte, ici, it) }
}

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun croiser(
  texte: String, ici: Point?, proches: () -> List<Trouve>, partout: () -> List<Trouve>, etablissements: (Int?) -> List<Trouve>,
): List<Lieu> {
  val adresse = ADRESSE.containsMatchIn(texte)
  val refus = ConcurrentLinkedQueue<Exception>()
  var disponible = true
  fun essayer(demande: () -> List<Trouve>): List<Trouve>? = try {
    demande()
  } catch (e: Exception) {
    if (e is Refus || e is NonConnecte) refus += e
    else if (e !is IOException && e !is JSONException) throw e
    null
  }
  fun magasins(rayonKm: Int?): List<Trouve>? {
    if (adresse) return emptyList()
    if (!disponible) return null
    return essayer { etablissements(rayonKm) }.also { disponible = it != null }
  }
  val paliers = if (ici == null) listOf(null) else PALIERS_KM
  try {
    return runBlocking(Dispatchers.IO) {
      val geocodages = listOf(proches, partout).map { async { essayer(it) } }
      val premiers = magasins(paliers.first())
      val adresses = geocodages.awaitAll()
      elargir(texte, ici, adresses.filterNotNull().flatten(), paliers, null in adresses) { if (it == paliers.first()) premiers else magasins(it) }
    }
  } catch (panne: IOException) {
    throw refus.poll() ?: panne
  }
}

@Throws(IOException::class)
fun elargir(
  texte: String, ici: Point?, adresses: List<Trouve>, paliers: List<Int?>, adressesEnPanne: Boolean = false, etablissements: (Int?) -> List<Trouve>?,
): List<Lieu> {
  val numero = NUMERO.find(texte)?.value?.takeUnless { ADRESSE.containsMatchIn(texte) }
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
    val trouves = (recus + adresses).filter { it.repondA(cles) && (numero == null || numero in mots(it.lieu.nom)) }.map(::situer)
    val communes = trouves.filter { it.commune && mots(it.lieu.nom) == voulu }
    val proches = trouves.filter { rayonKm == null || (it.lieu.distanceM ?: 0) <= rayonKm * 1000 }
    if (communes.isEmpty() && proches.isEmpty()) continue
    val precis = trouves.filterNot { trouve -> cles.all { commence(mots(trouve.lieu.nom), it) } }
    if (panne && rayonKm != paliers.first() && communes.isEmpty() && precis.isEmpty()) break
    return sansDoublons(communes + proches + precis)
      .sortedWith(compareBy({ it !in communes }, { rayonKm == null && mots(it.lieu.nom) - VIDES != listOfNotNull(numero) + cles }, { it.lieu.distanceM ?: 0 }))
      .map { it.lieu }.take(LIEUX_MAX)
  }
  if (panne || adressesEnPanne) throw IOException("recherche incomplète")
  return sansDoublons((adresses.filter { it.repondA(cles) } + repli + adresses).map(::situer)).map { it.lieu }.take(LIEUX_MAX)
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
    requete("$GEOCODAGE/reverse?" + formulaire(*zone.toTypedArray(), "index" to "address", "limit" to "1"), attenteMs = ATTENTE_RECHERCHE_MS)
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
    attenteMs = ATTENTE_RECHERCHE_MS,
  )
  if (reponse.statut != 200) throw IOException("géocodage ${reponse.statut}")
  return lireTrouves(JSONObject(reponse.corps), numero)
}

fun texteMagasins(texte: String) = texte.replace(VERS, " ")

@Throws(IOException::class, Refus::class, NonConnecte::class)
private fun chercherEtablissements(session: Session, texte: String, ici: Point?, rayonKm: Int?): List<Trouve> = lireEtablissements(
  lireEscale(
    session,
    "recherche?" + formulaire(
      "q" to texteMagasins(texte), *ici?.let(::zone).orEmpty().toTypedArray(), *listOfNotNull(rayonKm?.let { "rayon_km" to "$it" }).toTypedArray(),
    ),
    ATTENTE_RECHERCHE_MS,
  ),
)

fun lireEtablissements(reponse: JSONObject): List<Trouve> = reponse.optJSONArray("features").objets().mapNotNull { element ->
  val point = element.optJSONObject("geometry")?.optJSONArray("coordinates") ?: return@mapNotNull null
  val p = element.optJSONObject("properties") ?: return@mapNotNull null
  val (longitude, latitude) = point.optDouble(0) to point.optDouble(1)
  val gare = p.optString("osm_value") == "train_station" && !p.optString("name").contains("gare", ignoreCase = true)
  val nom = if (gare) "Gare ${p.optString("name")}".trim() else p.optString("name")
  if (nom.isEmpty() || latitude.isNaN() || longitude.isNaN()) return@mapNotNull null
  val ville = "${p.optString("postcode")} ${p.optString("city")}".trim()
  val rue = "${p.optString("housenumber")} ${p.optString("street")}".trim()
  val sorte = when (val nature = p.optString("osm_value")) {
    "fuel" -> Sorte.CARBURANT
    "parking" -> Sorte.PARKING
    "train_station", "bus_station" -> Sorte.GARE
    else -> if (p.optString("osm_key") == "shop" || nature in COMMERCES) Sorte.COMMERCE else Sorte.LIEU
  }
  (sorte == Sorte.CARBURANT) to Trouve(Lieu(nom, listOf(rue, ville).filter(String::isNotEmpty).joinToString(", "), latitude, longitude, sorte = sorte), ville)
}.sortedBy { it.first }.map { it.second }
