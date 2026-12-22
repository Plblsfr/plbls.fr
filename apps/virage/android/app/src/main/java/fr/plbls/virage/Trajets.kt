package fr.plbls.virage

import java.io.IOException
import java.util.Locale
import kotlin.math.roundToInt
import kotlin.math.roundToLong
import org.json.JSONObject
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

data class Trajet(
  val sansPeage: Boolean,
  val trace: List<Point>,
  val distanceM: Int,
  val dureeS: Int,
  val routes: List<String>,
  val peageCents: Int,
  val peageEstime: Boolean,
  val carburantCents: Int,
)

data class EnRoute(val arrivee: Lieu, val trajet: Trajet)

class Refus(val raison: Int) : Exception()

class NonConnecte : Exception()

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun demanderTrajets(session: Session, latitude: Double, longitude: Double, arrivee: Lieu): List<Trajet> {
  val jeton = session.jeton() ?: throw NonConnecte()
  val corps = JSONObject()
    .put("depart", JSONObject().put("lat", latitude).put("lon", longitude))
    .put("arrivee", JSONObject().put("lat", arrivee.latitude).put("lon", arrivee.longitude))
  val reponse = requete("${BuildConfig.ESCALE_URL}/trajets", corps.toString(), jeton = jeton)
  return when (reponse.statut) {
    200 -> lireTrajets(JSONObject(reponse.corps)).ifEmpty { throw Refus(R.string.sans_trajet) }
    401 -> throw NonConnecte()
    400 -> throw Refus(R.string.hors_de_france)
    403 -> throw Refus(R.string.acces_refuse)
    422 -> throw Refus(R.string.sans_trajet)
    429 -> throw Refus(R.string.trop_de_demandes)
    else -> throw Refus(R.string.service_indisponible)
  }
}

fun lireTrajets(reponse: JSONObject): List<Trajet> = reponse.optJSONArray("trajets").objets().map {
  val peage = it.getJSONObject("peage")
  val routes = it.getJSONArray("routes")
  Trajet(
    sansPeage = it.getString("type") == "sans_peage",
    trace = PolylineUtils.decode(it.getString("geometrie"), 6),
    distanceM = it.getInt("distance_m"),
    dureeS = it.getInt("duree_s"),
    routes = (0 until routes.length()).map(routes::getString),
    peageCents = peage.getInt("montant_cents"),
    peageEstime = peage.getString("statut") == "estime",
    carburantCents = it.getJSONObject("carburant").getInt("montant_cents"),
  )
}

fun texteDuree(secondes: Int): String {
  val minutes = (secondes / 60.0).roundToInt().coerceAtLeast(1)
  return if (minutes < 60) "$minutes min" else String.format(Locale.ROOT, "%d h %02d", minutes / 60, minutes % 60)
}

fun texteDistance(metres: Int): String = when {
  metres < 1000 -> "${(metres / 10.0).roundToInt() * 10} m"
  metres < 9950 -> String.format(Locale.FRANCE, "%.1f km", metres / 1000.0)
  else -> "${(metres / 1000.0).roundToLong()} km"
}

fun textePrix(cents: Int): String = String.format(Locale.FRANCE, "%.2f €", cents / 100.0)
