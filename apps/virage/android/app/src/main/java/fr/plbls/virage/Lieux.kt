package fr.plbls.virage

import android.location.Location
import java.io.IOException
import java.util.Locale
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

private const val GEOCODAGE = "https://data.geopf.fr/geocodage"
private const val VOISIN_M = 100
private val NUMERO = Regex("^\\d{1,4}(?=\\s|,|bis|ter)")

data class Lieu(val nom: String, val detail: String, val latitude: Double, val longitude: Double, val valeur: String = "", val distanceM: Int? = null)

enum class Genre(val code: String, val titre: Int) {
  CARBURANT("carburant", R.string.carburants),
  PARKING("parking", R.string.parkings),
  RECHARGE("recharge", R.string.recharge),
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
fun chercherLieux(texte: String, pres: Location?): List<Lieu> {
  val zone = pres?.let { arrayOf("lat" to approche(it.latitude), "lon" to approche(it.longitude)) }.orEmpty()
  val reponse = requete("$GEOCODAGE/search?" + formulaire("q" to texte, "index" to "address,poi", "autocomplete" to "1", "limit" to "8", *zone))
  if (reponse.statut != 200) throw IOException("géocodage ${reponse.statut}")
  return lireLieux(JSONObject(reponse.corps), NUMERO.find(texte)?.value)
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

fun approche(degres: Double) = String.format(Locale.ROOT, "%.2f", degres)

fun lireLieux(reponse: JSONObject, numero: String? = null): List<Lieu> =
  reponse.optJSONArray("features").objets().mapNotNull { element ->
    val point = element.optJSONObject("geometry")?.optJSONArray("coordinates") ?: return@mapNotNull null
    val p = element.optJSONObject("properties") ?: return@mapNotNull null
    val ville = p.premier("city")
    val commune = p.optString("type") == "municipality"
    val nom = if (commune) ville else p.premier("name")
    val detail = when {
      p.optString("_type") == "poi" -> listOf(p.premier("category").replaceFirstChar(Char::uppercase), ville)
      commune -> listOf(p.premier("postcode"), p.optString("context").split(", ").drop(1).firstOrNull().orEmpty())
      else -> listOf(p.premier("postcode"), ville)
    }.plus(if (p.optString("type") == "street" && numero != null && numero !in nom) "n° $numero introuvable, milieu de la rue" else "")
      .filter(String::isNotEmpty).joinToString(", ")
    val (longitude, latitude) = point.optDouble(0) to point.optDouble(1)
    if (nom.isEmpty() || latitude.isNaN() || longitude.isNaN()) null else Lieu(nom, detail, latitude, longitude)
  }.distinctBy { it.nom to it.detail }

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
      Genre.CARBURANT -> Triple(adresse.substringBeforeLast(", "), adresse.substringAfterLast(", ", ""), prix?.let(::texteLitre) ?: return@mapNotNull null)
      Genre.PARKING -> Triple(
        lieu.getString("nom"),
        listOfNotNull(nombre("places")?.let { "$it places" }, nombre("hauteur_cm")?.let { String.format(Locale.FRANCE, "%.2f m max", it / 100.0) }).joinToString(", "),
        if (d.optBoolean("gratuit")) "Gratuit" else nombre("tarif_1h_cents")?.let { "${textePrix(it)}/h" }.orEmpty(),
      )
      Genre.RECHARGE -> Triple(
        lieu.getString("nom").ifEmpty { adresse },
        listOfNotNull(nombre("prises")?.let { "$it prise${if (it > 1) "s" else ""}" }, "gratuit".takeIf { d.optBoolean("gratuit") }).joinToString(", "),
        nombre("puissance_kw")?.takeIf { it > 0 }?.let { "$it kW" }.orEmpty(),
      )
    }
    Lieu(nom, detail, lieu.getDouble("lat"), lieu.getDouble("lon"), valeur, lieu.getInt("distance_m")) to prix
  }
  return (if (genre == Genre.CARBURANT) lieux.sortedBy { it.second } else lieux).map { it.first }
}

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun demanderStations(session: Session, essence: Essence, reste: List<Point>): List<Lieu> = lireStations(
  envoyerEscale(session, "trajets/carburant", JSONObject().put("geometrie", PolylineUtils.encode(reste, 6)).put("carburant", essence.code)),
)

fun lireStations(reponse: JSONObject): List<Lieu> = reponse.optJSONArray("lieux").objets().map {
  val minutes = (it.getInt("detour_s") / 60.0).roundToInt()
  Lieu(
    it.getString("adresse"), "${it.getString("ville")}, ${if (minutes < 1) "sans détour" else "détour de $minutes min"}",
    it.getDouble("lat"), it.getDouble("lon"), texteLitre(it.getInt("prix_mil")), it.getInt("distance_m"),
  )
}

private fun texteLitre(prixMil: Int) = String.format(Locale.FRANCE, "%.3f €", prixMil / 1000.0)

private fun JSONObject.premier(cle: String): String =
  optJSONArray(cle)?.optString(0) ?: optString(cle)

fun JSONArray?.tableaux(): List<JSONArray> = this?.let { liste -> (0 until liste.length()).mapNotNull(liste::optJSONArray) }.orEmpty()

fun JSONArray?.objets(): List<JSONObject> = this?.let { liste -> (0 until liste.length()).mapNotNull(liste::optJSONObject) }.orEmpty()
