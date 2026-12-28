package fr.plbls.virage

import java.io.IOException
import java.util.Locale
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.geojson.Point

private const val PAS_M = 25.0
private const val COULOIR_M = 35.0
private const val COULOIR_POINT_M = 60.0
private const val COULOIR_FERMETURE_M = 15.0
private const val PART_COMMUNE = 0.4
private const val COMMUN_M = 150.0
private const val AFFICHAGE_M = 2000.0
private const val PRECISION_M = 200.0
private const val MEME_LIEU_M = 300.0
private const val OUBLI_MS = 5 * 60_000L
private const val SIGNAL_M = 1500
const val ZONE = "zone_danger"
private const val FERMETURE = "fermeture"
private const val BOUCHON = "bouchon"
private const val TRAFICOLOR = "traficolor"
private const val ATTENTE_MIN_S = 120
private val DISCRETS = setOf("travaux", "voie_fermee", "limitation")

data class Alerte(
  val id: String,
  val genre: String,
  val titre: String,
  val points: List<Point>,
  val cap: Int? = null,
  val retardS: Int = 0,
  val kmh: Int? = null,
  val source: String = "",
)

data class Bulletin(val alertes: List<Alerte>, val manquantes: Set<String>, val recu: Long, val echec: Boolean = false, val horizonM: Double = 0.0)

data class Reperee(val alerte: Alerte, val debut: Double, val fin: Double, val ecart: Double = 0.0) {
  private val longueur by lazy { Ligne(alerte.points).longueur }
  val bouchon get() = alerte.genre == BOUCHON
  val fermee get() = alerte.genre == FERMETURE && ecart <= COULOIR_FERMETURE_M

  fun retardS(parcouru: Double): Int = when {
    fin <= parcouru -> 0
    longueur <= 0 -> alerte.retardS
    else -> (alerte.retardS * ((fin - max(debut, parcouru)) / longueur).coerceAtMost(1.0)).roundToInt()
  }

  fun discrete(parcouru: Double) =
    alerte.genre in DISCRETS || alerte.genre == BOUCHON && alerte.source == TRAFICOLOR && retardS(parcouru) < ATTENTE_MIN_S
}

data class Proche(val alerte: Alerte, val distanceM: Int, val resteM: Int) {
  val dedans get() = distanceM == 0
  val zone get() = alerte.genre == ZONE
  val signalee get() = distanceM <= SIGNAL_M
}

data class Cadre(val ouest: Double, val sud: Double, val est: Double, val nord: Double) {
  fun contient(p: Point) = p.longitude() in ouest..est && p.latitude() in sud..nord

  fun texte(): String = String.format(Locale.ROOT, "%.2f,%.2f,%.2f,%.2f", ouest - 0.01, sud - 0.01, est + 0.01, nord + 0.01)
}

fun cadre(points: List<Point>, marge: Double = 0.0) = Cadre(
  points.minOf(Point::longitude) - marge, points.minOf(Point::latitude) - marge,
  points.maxOf(Point::longitude) + marge, points.maxOf(Point::latitude) + marge,
)

@Throws(IOException::class, Refus::class, NonConnecte::class)
fun demanderAlertes(session: Session, cadre: Cadre, trafic: Boolean = true): Bulletin = lireAlertes(
  lireEscale(session, "alertes?" + formulaire("bbox" to cadre.texte(), "trafic" to if (trafic) "oui" else "non")), System.currentTimeMillis(),
)

fun completer(recu: Bulletin, cadre: Cadre, loin: List<Alerte>): Bulletin {
  val connues = recu.alertes.mapTo(mutableSetOf(), Alerte::id)
  return recu.copy(alertes = recu.alertes + loin.filter { it.id !in connues && it.points.none(cadre::contient) })
}

fun lireAlertes(reponse: JSONObject, recu: Long): Bulletin {
  val sources = reponse.getJSONObject("sources")
  val manquantes = sources.keys().asSequence().filter { nom ->
    val source = sources.getJSONObject(nom)
    source.optString("etat") != "fraiche" && source.optBoolean("active", true)
  }.toSet()
  val alertes = reponse.optJSONArray("features").objets().mapNotNull { element ->
    val p = element.optJSONObject("properties") ?: return@mapNotNull null
    val points = element.optJSONObject("geometry")?.let(::lirePoints).orEmpty()
    if (points.isEmpty()) return@mapNotNull null
    Alerte(
      p.getString("id"), p.getString("genre"), p.getString("titre"), points,
      if (p.isNull("cap")) null else p.getInt("cap"), p.optInt("retard_s"), p.optInt("kmh").takeIf { it in LIMITES_KMH },
      p.optString("source"),
    )
  }
  return Bulletin(alertes, manquantes, recu)
}

private fun lirePoints(geometrie: JSONObject): List<Point> {
  val c = geometrie.optJSONArray("coordinates") ?: return emptyList()
  fun point(p: JSONArray) = Point.fromLngLat(p.getDouble(0), p.getDouble(1))
  return if (geometrie.optString("type") == "Point") listOf(point(c)) else (0 until c.length()).map { point(c.getJSONArray(it)) }
}

fun reperer(alertes: List<Alerte>, route: Ligne): List<Reperee> {
  if (route.points.size < 2) return emptyList()
  val etendue = cadre(route.points, 0.001)
  return alertes.mapNotNull { alerte ->
    val zone = cadre(alerte.points, 0.001)
    if (zone.est < etendue.ouest || zone.ouest > etendue.est || zone.nord < etendue.sud || zone.sud > etendue.nord) return@mapNotNull null
    val premier = premierSegment(route, zone) ?: return@mapNotNull null
    placer(alerte, route, route.cumul[premier.first], route.cumul[premier.last])
  }.sortedBy(Reperee::debut)
}

fun zonesContraires(alertes: List<Alerte>, route: Ligne): Set<String> {
  val zones = alertes.filter { it.genre == ZONE && it.cap != null }
  return reperer(zones.map { it.copy(cap = null) }, route).mapTo(mutableSetOf()) { it.alerte.id } - reperer(zones, route).map { it.alerte.id }.toSet()
}

private fun premierSegment(route: Ligne, zone: Cadre): IntRange? {
  fun touche(i: Int): Boolean {
    val (a, b) = route.points[i - 1] to route.points[i]
    return max(a.longitude(), b.longitude()) >= zone.ouest && min(a.longitude(), b.longitude()) <= zone.est &&
      max(a.latitude(), b.latitude()) >= zone.sud && min(a.latitude(), b.latitude()) <= zone.nord
  }
  val debut = (1..route.points.lastIndex).firstOrNull(::touche) ?: return null
  return debut - 1..(route.points.lastIndex downTo debut).first(::touche)
}

private fun placer(alerte: Alerte, route: Ligne, de: Double, a: Double): Reperee? {
  fun projeter(p: Point) = route.projeter(p.latitude(), p.longitude(), de, a, de)
  if (alerte.points.size < 2) {
    val (ecart, lieu) = projeter(alerte.points.first())
    val oppose = alerte.cap?.let { ecartDeCap(route.cap(lieu), it.toDouble()) > 90 } ?: false
    return if (ecart > COULOIR_POINT_M || oppose) null else Reperee(alerte, lieu, lieu, ecart)
  }
  val trace = Ligne(alerte.points)
  val pas = (trace.longueur / PAS_M).roundToInt().coerceIn(1, 400)
  val lieux = (0..pas).map { projeter(trace.point(trace.longueur * it / pas)) }.filter { it.first <= COULOIR_M }.map { it.second }
  if (lieux.isEmpty()) return null
  if (alerte.cap != null && lieux.last() < lieux.first()) return null
  val (debut, fin) = lieux.min() to lieux.max()
  return if (fin - debut < min(COMMUN_M, PART_COMMUNE * trace.longueur)) null else Reperee(alerte, debut, fin)
}

class Veille {
  private val vues = mutableMapOf<String, Long>()

  fun avancer(reperees: List<Reperee>, parcouru: Double, vitesse: Double, maintenant: Long): Pair<Proche?, String?> {
    val devant = reperees.filter { it.fin >= parcouru - if (it.fin > it.debut) 0.0 else PAS_M }
    val premiere = devant.firstOrNull { it.debut - parcouru < AFFICHAGE_M } ?: return null to null
    val dedans = devant.filter { it.debut <= parcouru }
    val couverte = dedans.filter { it.alerte.genre == ZONE }.maxOfOrNull(Reperee::fin) ?: -1.0
    val affichee = dedans.firstOrNull { it.alerte.genre == ZONE }
      ?: devant.firstOrNull { it.debut - parcouru in 0.0..AFFICHAGE_M && !it.discrete(parcouru) }
      ?: premiere
    val distance = (affichee.debut - parcouru).coerceAtLeast(0.0)
    val proche = Proche(affichee.alerte, distance.arrondi(), ((if (distance > 0) affichee.fin else max(couverte, affichee.fin)) - parcouru).arrondi())
    vues.values.removeAll { maintenant - it > OUBLI_MS }
    val nouvelles = devant.filter { it.debut - parcouru <= seuil(vitesse) && !it.discrete(parcouru) && vues.put(it.alerte.id, maintenant) == null }
      .filterNot { it.alerte.genre == ZONE && it.debut > parcouru && it.debut <= couverte }
      .fold(emptyList<Reperee>()) { dites, suivante ->
        if (dites.any { it.alerte.titre == suivante.alerte.titre && suivante.debut <= it.fin + MEME_LIEU_M }) dites else dites + suivante
      }
    return proche to nouvelles.joinToString(". ") { annonce(it, parcouru) }.ifEmpty { null }
  }

  private fun annonce(reperee: Reperee, parcouru: Double): String {
    val distance = reperee.debut - parcouru
    val attente = (reperee.retardS(parcouru) / 60.0).roundToInt()
    val ou = if (distance < PAS_M) "" else " dans ${distanceParlee(distance)}"
    return reperee.alerte.titre + ou + if (attente > 0) ", $attente minute${if (attente > 1) "s" else ""} d'attente" else ""
  }

  private fun seuil(vitesse: Double) = when {
    vitesse >= 22 -> 1500.0
    vitesse >= 13 -> 800.0
    else -> 400.0
  }
}

private fun Double.arrondi() = coerceAtLeast(0.0).let { if (it > PRECISION_M) (it / 50).roundToInt() * 50 else (it / 10).roundToInt() * 10 }
