package fr.plbls.virage

import android.location.Location
import java.io.File
import java.io.IOException
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.absoluteValue
import kotlin.math.roundToInt
import org.json.JSONObject
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

private const val VITESSE_AVEC_CAP = 2f
private const val CONSO_MAX_L_100 = 40.0
private const val PART_VERIFIEE = 0.95
private val SORTIES = 20..24
private val TUTOIEMENT = mapOf(
  "vous êtes arrivé à votre destination" to "tu es à destination",
  "vous êtes arrivé à" to "tu es à",
  "vous arriverez à votre destination" to "tu arriveras à destination",
  "vous arriverez" to "tu arriveras",
  "votre destination" to "ta destination",
  "prenez" to "prends",
  "continuez" to "continue",
  "entrez" to "entre",
  "tournez" to "tourne",
  "gardez" to "garde",
  "serrez" to "serre",
  "quittez" to "quitte",
  "restez" to "reste",
  "sortez" to "sors",
  "faites" to "fais",
  "conduisez" to "conduis",
  "allez" to "va",
  "insérez-vous" to "insère-toi",
)
private val VOUVOIEMENT = Regex("(?<=^|[.,] | et )(${TUTOIEMENT.keys.joinToString("|")})(?= |\\.|$)", RegexOption.IGNORE_CASE)

data class Trajet(
  val genre: String,
  val trace: List<Point>,
  val distanceM: Int,
  val dureeS: Int,
  val routes: List<String>,
  val peageCents: Int,
  val peageEstime: Boolean,
  val carburantCents: Int,
  val manoeuvres: List<Manoeuvre> = emptyList(),
  val retardS: Int = 0,
  val fermeture: Boolean = false,
  val bouchonsInconnus: Boolean = false,
  val bouchonsJusquaM: Int? = null,
  val limites: List<Pair<Int, Limite>> = emptyList(),
  val secouru: Boolean = false,
  val radars: Int? = null,
) {
  val sansPeage get() = genre == "sans_peage"
  val duTelephone get() = secouru || genre == HORS_RESEAU
  val totalS get() = dureeS + retardS
  val totalCents get() = peageCents + carburantCents
}

data class EnRoute(
  val arrivee: Lieu,
  val trajet: Trajet? = null,
  val eviterPeages: Boolean = trajet?.sansPeage == true,
  val etape: Lieu? = null,
  val eviterAutoroutes: Boolean = false,
  val eviterFerries: Boolean = false,
)

fun retrouver(trajets: List<Trajet>, ancien: Trajet?) = trajets.firstOrNull { it.genre == ancien?.genre } ?: trajets.first()

fun JSONObject.eviter(route: EnRoute): JSONObject =
  put("eviter_peages", route.eviterPeages).put("eviter_autoroutes", route.eviterAutoroutes).put("eviter_ferries", route.eviterFerries)

class Refus(val raison: Int) : Exception()

class NonConnecte : Exception()

fun Location.capUtile() = bearing.toInt().mod(360).takeIf { hasBearing() && speed > VITESSE_AVEC_CAP }

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun Virage.demanderTrajets(position: Location, route: EnRoute, attenteMs: Int = ATTENTE_MS, recalcul: Boolean = false): List<Trajet> {
  fun lieu(latitude: Double, longitude: Double) = JSONObject().put("lat", latitude).put("lon", longitude)
  val corps = JSONObject()
    .put("depart", lieu(position.latitude, position.longitude).putOpt("cap", position.capUtile()))
    .put("arrivee", lieu(route.arrivee.latitude, route.arrivee.longitude))
    .eviter(route)
    .put("recalcul", recalcul)
    .put("carburant", reglages.essence.code)
    .putOpt("conso_l_100", reglages.consommation)
    .putOpt("etape", route.etape?.let { lieu(it.latitude, it.longitude) })
  return lireTrajets(envoyerEscale(session, "trajets", corps, attenteMs)).ifEmpty { throw Refus(R.string.sans_trajet) }
}

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun envoyerEscale(session: Session, chemin: String, corps: JSONObject, attenteMs: Int = ATTENTE_MS): JSONObject =
  interroger(session, chemin, corps.toString(), attenteMs)

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun lireEscale(session: Session, chemin: String, attenteMs: Int = ATTENTE_MS): JSONObject =
  interroger(session, chemin, null, attenteMs)

@Throws(IOException::class, NonConnecte::class)
fun statutEscale(session: Session, methode: String, chemin: String, corps: String? = null): Int =
  requete("${BuildConfig.ESCALE_URL}/$chemin", corps, jeton = session.jeton() ?: throw NonConnecte(), methode = methode).statut

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun lireSablier(session: Session, chemin: String): JSONObject {
  val reponse = requete("${BuildConfig.SABLIER_URL}/$chemin", jeton = session.jeton() ?: throw NonConnecte())
  return when (reponse.statut) {
    200 -> JSONObject(reponse.corps)
    401 -> throw NonConnecte()
    403 -> throw Refus(R.string.stats_acces_refuse)
    else -> throw Refus(R.string.stats_indisponibles)
  }
}

private fun interroger(session: Session, chemin: String, corps: String?, attenteMs: Int): JSONObject {
  val debut = System.nanoTime()
  val jeton = session.jeton(attenteMs) ?: throw NonConnecte()
  val reste = attenteMs - ((System.nanoTime() - debut) / 1_000_000).toInt()
  return accepter(
    session.journal.appeler(chemin) { requete("${BuildConfig.ESCALE_URL}/$chemin", corps, jeton = jeton, attenteMs = reste.coerceAtLeast(1)) },
  )
}

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun recevoirEscale(session: Session, chemin: String, vers: File): Boolean {
  val jeton = session.jeton() ?: throw NonConnecte()
  val statut = recevoir("${BuildConfig.ESCALE_URL}/$chemin", vers, jeton)
  if (statut !in listOf(200, 404)) accepter(Reponse(statut, ""))
  return statut == 200
}

private fun accepter(reponse: Reponse): JSONObject = when (reponse.statut) {
  200 -> JSONObject(reponse.corps)
  401 -> throw NonConnecte()
  400 -> throw Refus(if (reponse.corps.contains("invalid_position")) R.string.hors_de_france else R.string.service_indisponible)
  403 -> throw Refus(R.string.acces_refuse)
  422 -> throw Refus(R.string.sans_trajet)
  429 -> throw Refus(R.string.trop_de_demandes)
  else -> throw Refus(R.string.service_indisponible)
}

fun lireTrajets(reponse: JSONObject): List<Trajet> = reponse.optJSONArray("trajets").objets().map {
  val peage = it.getJSONObject("peage")
  val routes = it.getJSONArray("routes")
  val trace = PolylineUtils.decode(it.getString("geometrie"), 6)
  val distance = it.getInt("distance_m")
  val trafic = it.optJSONObject("trafic")?.takeIf { t -> t.optBoolean("active") }
  val absent = trafic?.optString("etat") == "absente"
  Trajet(
    genre = it.getString("type"),
    trace = trace,
    distanceM = distance,
    dureeS = it.getInt("duree_s"),
    routes = (0 until routes.length()).map(routes::getString),
    peageCents = peage.getInt("montant_cents"),
    peageEstime = peage.getString("statut") == "estime",
    carburantCents = it.getJSONObject("carburant").getInt("montant_cents"),
    manoeuvres = it.optJSONArray("manoeuvres").objets().map { manoeuvre -> lireManoeuvre(manoeuvre, trace.lastIndex) }.let { liste -> decrire(liste, trace) },
    retardS = it.optInt("retard_s"),
    fermeture = it.optBoolean("fermeture"),
    bouchonsInconnus = absent,
    bouchonsJusquaM = trafic?.optInt("verifie_m", distance)?.takeIf { m -> !absent && m < PART_VERIFIEE * distance },
    limites = it.optJSONArray("limites").tableaux().map { l -> l.getInt(0).coerceIn(0, trace.lastIndex) to Limite(if (l.isNull(1)) null else l.getInt(1), l.optBoolean(2)) },
    radars = if (it.isNull("radars")) null else it.getInt("radars"),
  )
}

fun tutoyer(phrase: String) = VOUVOIEMENT.replace(phrase) {
  val tu = TUTOIEMENT.getValue(it.value.lowercase())
  if (it.value.first().isUpperCase()) tu.replaceFirstChar(Char::uppercase) else tu
}

fun lireManoeuvre(manoeuvre: JSONObject, fin: Int): Manoeuvre {
  fun texte(cle: String) = if (manoeuvre.isNull(cle)) "" else manoeuvre.getString(cle)
  fun phrase(cle: String) = tutoyer(texte(cle))
  val type = manoeuvre.getInt("type")
  val numero = if (type in SORTIES) texte("numero") else ""
  return Manoeuvre(
    type = type,
    debut = manoeuvre.getInt("debut").coerceIn(0, fin),
    dureeS = manoeuvre.getDouble("duree_s"),
    sortie = manoeuvre.optInt("sortie"),
    nom = texte("panneau").ifEmpty { texte("rue") }.ifEmpty { if (numero.isEmpty()) phrase("texte") else "" },
    texte = phrase("texte"),
    alerte = phrase("alerte"),
    avant = phrase("avant"),
    apres = phrase("apres"),
    rue = texte("rue"),
    numero = numero,
    voies = manoeuvre.optJSONArray("voies").tableaux().map { Voie(it.optInt(0), it.optInt(1)) }.takeIf { voies -> voies.any { it.prise != 0 } }.orEmpty(),
  )
}

fun texteHeure(heure: Long, fuseau: ZoneId = ZoneId.systemDefault()): String =
  DateTimeFormatter.ofPattern("H\u00a0'h'\u00a0mm").format(Instant.ofEpochMilli(heure).atZone(fuseau))

fun texteDuree(secondes: Int): String {
  val minutes = (secondes / 60.0).roundToInt().coerceAtLeast(1)
  return if (minutes < 60) "$minutes\u00a0min" else String.format(Locale.ROOT, "%d\u00a0h\u00a0%02d", minutes / 60, minutes % 60)
}

fun texteEcart(trajet: Trajet, choisi: Trajet): String {
  fun signe(ecart: Int) = if (ecart > 0) "+" else "−"
  val minutes = (trajet.totalS / 60.0).roundToInt() - (choisi.totalS / 60.0).roundToInt()
  val euros = (trajet.totalCents / 100.0).roundToInt() - (choisi.totalCents / 100.0).roundToInt()
  val duree = if (minutes == 0) "même durée" else "${signe(minutes)}\u00a0${texteDuree(minutes.absoluteValue * 60)}"
  return if (euros == 0) duree else "$duree, ${signe(euros)}\u00a0${euros.absoluteValue}\u00a0€"
}

fun totalTrajet(trajet: Trajet): String? = if (trajet.genre == HORS_RESEAU) null else texteTotal(trajet.totalCents)

fun texteTotal(cents: Int): String = if (cents < 100) "moins de 1\u00a0€" else "environ ${(cents / 100.0).roundToInt()}\u00a0€"

fun texteDistance(metres: Int): String = when {
  metres < 1000 -> "${(metres / 10.0).roundToInt() * 10}\u00a0m"
  metres < 9950 -> String.format(Locale.FRANCE, "%.1f\u00a0km", metres / 1000.0)
  else -> "${texteNombre((metres / 1000.0).roundToInt())}\u00a0km"
}

fun texteNombre(nombre: Int): String = String.format(Locale.FRANCE, "%,d", nombre)

fun lireConso(texte: String): Double? = texte.trim().replace(',', '.').toDoubleOrNull()?.takeIf { it > 0 && it <= CONSO_MAX_L_100 }

fun texteConso(litres: Double): String = DecimalFormat("0.##", DecimalFormatSymbols(Locale.FRANCE)).format(litres)

fun textePrix(cents: Int): String = String.format(Locale.FRANCE, "%,.2f\u00a0€", cents / 100.0)
