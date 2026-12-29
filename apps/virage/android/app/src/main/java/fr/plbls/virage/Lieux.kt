package fr.plbls.virage

import android.location.Location
import java.io.IOException
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import java.util.Locale
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

const val GEOCODAGE = BuildConfig.GEOPF_URL + "/geocodage"
private const val VOISIN_M = 100

enum class Sorte(val icone: Int) {
  LIEU(R.drawable.ic_lieu),
  VILLE(R.drawable.ic_ville),
  RUE(R.drawable.ic_rue),
  GARE(R.drawable.ic_gare),
  COMMERCE(R.drawable.ic_commerce),
  CARBURANT(R.drawable.ic_carburant),
  PARKING(R.drawable.ic_parking),
  RECHARGE(R.drawable.ic_recharge),
}

data class Lieu(
  val nom: String,
  val detail: String,
  val latitude: Double,
  val longitude: Double,
  val valeur: String = "",
  val distanceM: Int? = null,
  val sorte: Sorte = Sorte.LIEU,
  val note: String = "",
)

enum class Genre(val code: String, val titre: Int, val sorte: Sorte) {
  CARBURANT("carburant", R.string.carburants, Sorte.CARBURANT),
  PARKING("parking", R.string.parkings, Sorte.PARKING),
  RECHARGE("recharge", R.string.recharge, Sorte.RECHARGE),
}

enum class Essence(val code: String, val nom: String) {
  E10("e10", "SP95-E10"),
  GAZOLE("gazole", "Gazole"),
  SP98("sp98", "SP98"),
  SP95("sp95", "SP95"),
  E85("e85", "E85"),
  GPLC("gplc", "GPL"),
}

@Throws(IOException::class)
fun nommerPoint(latitude: Double, longitude: Double): Lieu? {
  val reponse = requete("$GEOCODAGE/reverse?" + formulaire("lat" to latitude.toString(), "lon" to longitude.toString(), "index" to "address", "limit" to "1"))
  return if (reponse.statut == 200) lireVoisin(JSONObject(reponse.corps), latitude, longitude) else null
}

fun lireVoisin(reponse: JSONObject, latitude: Double, longitude: Double): Lieu? {
  val distance = reponse.optJSONArray("features").objets().firstOrNull()?.optJSONObject("properties")?.optInt("distance", Int.MAX_VALUE)
  if (distance == null || distance > VOISIN_M) return null
  return lireLieux(reponse).firstOrNull()?.copy(latitude = latitude, longitude = longitude)
}

fun List<Lieu>.depuis(position: Location?): List<Lieu> = if (position == null) this else {
  val ici = Point.fromLngLat(position.longitude, position.latitude)
  map { it.copy(distanceM = ecart(ici, Point.fromLngLat(it.longitude, it.latitude)).roundToInt()) }
}

fun approche(degres: Double) = String.format(Locale.ROOT, "%.2f", degres)

fun lireLieux(reponse: JSONObject, numero: String? = null): List<Lieu> = lireTrouves(reponse, numero).map { it.lieu }

fun lireTrouves(reponse: JSONObject, numero: String? = null): List<Trouve> =
  reponse.optJSONArray("features").objets().mapNotNull { element ->
    val point = element.optJSONObject("geometry")?.optJSONArray("coordinates") ?: return@mapNotNull null
    val p = element.optJSONObject("properties") ?: return@mapNotNull null
    val ville = p.premier("city")
    val commune = p.optString("type") == "municipality"
    val categories = p.optJSONArray("category").textes()
    val sorte = when {
      commune || "commune" in categories -> Sorte.VILLE
      p.optString("type") == "street" -> Sorte.RUE
      categories.any { it.startsWith("gare") || it == "station de métro" || it == "station de tramway" } -> Sorte.GARE
      "parking" in categories -> Sorte.PARKING
      else -> Sorte.LIEU
    }
    val nom = if (commune) ville else p.premier("name")
    val detail = when {
      p.optString("_type") == "poi" -> listOf(p.premier("category").replaceFirstChar(Char::uppercase), ville)
      commune -> listOf(p.premier("postcode"), p.optString("context").split(", ").drop(1).firstOrNull().orEmpty())
      else -> listOf(p.premier("postcode"), ville)
    }.plus(if (p.optString("type") == "street" && numero != null && numero !in nom) "n°\u00a0$numero introuvable, milieu de la rue" else "")
      .filter(String::isNotEmpty).joinToString(", ")
    val (longitude, latitude) = point.optDouble(0) to point.optDouble(1)
    if (nom.isEmpty() || latitude.isNaN() || longitude.isNaN()) null
    else Trouve(Lieu(nom, detail, latitude, longitude, sorte = sorte), "${p.premier("postcode")} $ville", commune)
  }.distinctBy { it.lieu.nom to it.lieu.detail }

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun demanderProches(session: Session, genre: Genre, essence: Essence, ici: Location): List<Lieu> = lireProches(
  lireEscale(
    session,
    "lieux?" + formulaire("genre" to genre.code, "lat" to ici.latitude.toString(), "lon" to ici.longitude.toString(), "rayon_km" to "15"),
  ),
  genre, essence,
)

fun lireProches(reponse: JSONObject, genre: Genre, essence: Essence): List<Lieu> {
  val lieux = reponse.optJSONArray("lieux").objets().mapNotNull { lieu ->
    val d = lieu.getJSONObject("details")
    fun nombre(cle: String) = if (d.isNull(cle)) null else d.getInt(cle)
    val prix = d.optJSONObject("prix_mil")?.optInt(essence.code)?.takeIf { it > 0 }
    val adresse = lieu.getString("adresse")
    val (nom, detail, valeur) = when (genre) {
      Genre.CARBURANT -> {
        val (titre, suite) = nommerStation(lieu.optString("nom"), adresse.substringBeforeLast(", "), adresse.substringAfterLast(", ", ""))
        Triple(titre, suite, prix?.let(::texteLitre) ?: return@mapNotNull null)
      }
      Genre.PARKING -> Triple(
        lieu.getString("nom"),
        listOfNotNull(nombre("places")?.let { "$it places" }, nombre("hauteur_cm")?.let { String.format(Locale.FRANCE, "%.2f\u00a0m max", it / 100.0) }).joinToString(", "),
        if (d.optBoolean("gratuit")) "Gratuit" else nombre("tarif_1h_cents")?.let { "${textePrix(it)}/h" }.orEmpty(),
      )
      Genre.RECHARGE -> Triple(
        lieu.getString("nom").ifEmpty { adresse },
        listOfNotNull(nombre("prises")?.let { "$it prise${if (it > 1) "s" else ""}" }, "gratuit".takeIf { d.optBoolean("gratuit") }).joinToString(", "),
        nombre("puissance_kw")?.takeIf { it > 0 }?.let { "$it\u00a0kW" }.orEmpty(),
      )
    }
    val note = agePrix(d.optJSONObject("prix_majs")?.optString(essence.code).orEmpty())
    Lieu(nom, detail, lieu.getDouble("lat"), lieu.getDouble("lon"), valeur, lieu.getInt("distance_m"), genre.sorte, note) to prix
  }
  return (if (genre == Genre.CARBURANT) lieux.sortedBy { it.second } else lieux).map { it.first }
}

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun demanderStations(session: Session, essence: Essence, reste: List<Point>, route: EnRoute): List<Lieu> = lireStations(
  envoyerEscale(session, "trajets/carburant", JSONObject().put("geometrie", PolylineUtils.encode(reste, 6)).put("carburant", essence.code).eviter(route)),
)

fun lireStations(reponse: JSONObject): List<Lieu> = reponse.optJSONArray("lieux").objets().map {
  val minutes = (it.getInt("detour_s") / 60.0).roundToInt()
  val (nom, detail) = nommerStation(it.optString("nom"), it.getString("adresse"), it.getString("ville"))
  Lieu(
    nom, "${if (minutes < 1) "Sans détour" else "Détour de $minutes\u00a0min"}, $detail",
    it.getDouble("lat"), it.getDouble("lon"), texteLitre(it.getInt("prix_mil")), it.getInt("distance_m"), Sorte.CARBURANT,
    if (it.isNull("prix_maj_at")) "" else agePrix(it.getString("prix_maj_at")),
  )
}

private fun nommerStation(marque: String, adresse: String, ville: String) =
  if (marque.isEmpty()) adresse to ville else marque to listOf(adresse, ville).filter(String::isNotEmpty).joinToString(", ")

fun agePrix(instant: String, aujourdhui: LocalDate = LocalDate.now()): String {
  if (instant.isEmpty()) return ""
  return when (val jours = ChronoUnit.DAYS.between(Instant.parse(instant).atZone(ZoneId.systemDefault()).toLocalDate(), aujourdhui)) {
    in Long.MIN_VALUE..0 -> "Prix d’aujourd’hui"
    1L -> "Prix d’hier"
    else -> "Prix d’il y a $jours\u00a0jours"
  }
}

private fun texteLitre(prixMil: Int) = String.format(Locale.FRANCE, "%.3f\u00a0€", prixMil / 1000.0)

private fun JSONObject.premier(cle: String): String =
  optJSONArray(cle)?.optString(0) ?: optString(cle)

fun JSONArray?.tableaux(): List<JSONArray> = this?.let { liste -> (0 until liste.length()).mapNotNull(liste::optJSONArray) }.orEmpty()

fun JSONArray?.textes(): List<String> = this?.let { liste -> (0 until liste.length()).map(liste::optString) }.orEmpty()

fun JSONArray?.objets(): List<JSONObject> = this?.let { liste -> (0 until liste.length()).mapNotNull(liste::optJSONObject) }.orEmpty()
