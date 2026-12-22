package fr.plbls.virage

import android.location.Location
import java.io.IOException
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

private const val GEOCODAGE = "https://data.geopf.fr/geocodage/search"

data class Lieu(val nom: String, val detail: String, val latitude: Double, val longitude: Double)

@Throws(IOException::class)
fun chercherLieux(texte: String, pres: Location?): List<Lieu> {
  val zone = pres?.let { arrayOf("lat" to approche(it.latitude), "lon" to approche(it.longitude)) }.orEmpty()
  val reponse = requete("$GEOCODAGE?" + formulaire("q" to texte, "index" to "address,poi", "autocomplete" to "1", "limit" to "8", *zone))
  if (reponse.statut != 200) throw IOException("géocodage ${reponse.statut}")
  return lireLieux(JSONObject(reponse.corps))
}

fun approche(degres: Double) = String.format(Locale.ROOT, "%.2f", degres)

fun lireLieux(reponse: JSONObject): List<Lieu> =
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
    }.filter(String::isNotEmpty).joinToString(", ")
    val (longitude, latitude) = point.optDouble(0) to point.optDouble(1)
    if (nom.isEmpty() || latitude.isNaN() || longitude.isNaN()) null else Lieu(nom, detail, latitude, longitude)
  }.distinctBy { it.nom to it.detail }

private fun JSONObject.premier(cle: String): String =
  optJSONArray(cle)?.optString(0) ?: optString(cle)

fun JSONArray?.objets(): List<JSONObject> = this?.let { liste -> (0 until liste.length()).mapNotNull(liste::optJSONObject) }.orEmpty()
