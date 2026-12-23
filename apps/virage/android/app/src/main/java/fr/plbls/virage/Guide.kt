package fr.plbls.virage

import java.util.Locale
import kotlin.math.max
import kotlin.math.roundToInt
import org.maplibre.geojson.Point

const val RETOUR_M = 50.0
const val AVANCE_M = 1500.0
private const val ECART_M = 45.0
private const val ECART_TOURNE_M = 20.0
private const val ANGLE_TOURNE = 60.0
private const val ECARTS_AVANT_RECALCUL = 2
private const val ARRIVEE_M = 30.0
private const val MINUTE_MS = 60_000L
private const val ENTREE_ROND = 26
private const val SORTIE_ROND = 27
private const val ABORDS_M = 30.0
private const val ANGLE_MIN = 45

data class Manoeuvre(
  val type: Int,
  val debut: Int,
  val dureeS: Double,
  val sortie: Int,
  val nom: String,
  val texte: String,
  val alerte: String,
  val avant: String,
  val apres: String,
  val rue: String = "",
  val angle: Int? = null,
)

data class Guidage(
  val prochaine: Manoeuvre,
  val suivante: Manoeuvre?,
  val distanceM: Int,
  val resteM: Int,
  val resteS: Int,
  val heure: Long,
  val horsRoute: Boolean,
  val arrive: Boolean,
  val limite: Limite? = null,
  val rue: String = "",
)

class Guide(private val trajet: Trajet) {
  val ligne = Ligne(trajet.trace)
  private val manoeuvres = trajet.manoeuvres
  private val limites = trajet.limites.map { (debut, limite) -> ligne.cumul[debut] to limite }
  private val departs = manoeuvres.map { ligne.cumul[it.debut] }
  var parcouru = 0.0
    private set
  private var ecarts = 0
  private var prochaine = 0
  private var annonce = Double.MAX_VALUE

  fun avancer(latitude: Double, longitude: Double, precision: Double, vitesse: Double, maintenant: Long, cap: Int? = null): Pair<Guidage, String?> {
    var (ecart, lieu) = ligne.projeter(latitude, longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru)
    if (ecart > ligne.tolerance(lieu, precision, cap)) {
      val partout = ligne.projeter(latitude, longitude, 0.0, ligne.longueur, parcouru)
      ecart = partout.first
      lieu = partout.second
    }
    if (ecart <= ligne.tolerance(lieu, precision, cap)) {
      ecarts = 0
      parcouru = lieu
    } else {
      ecarts++
    }
    val horsRoute = ecarts >= ECARTS_AVANT_RECALCUL
    val rang = departs.indexOfFirst { it > parcouru }.let { if (it < 0) manoeuvres.lastIndex else it }
    val distance = (departs[rang] - parcouru).coerceAtLeast(0.0)
    val reste = ligne.longueur - parcouru
    val arrive = !horsRoute && reste < ARRIVEE_M
    val voix = when {
      ecarts > 0 -> null
      rang != prochaine -> franchir(rang, distance, vitesse) ?: annoncer(rang, distance, vitesse, arrive)
      else -> annoncer(rang, distance, vitesse, arrive)
    }
    val limite = if (ecarts > 0) null else limites.lastOrNull { it.first <= parcouru }?.second
    val secondes = resteS(rang, distance)
    return Guidage(
      manoeuvres[rang], manoeuvres.getOrNull(rang + if (sortDuRond(rang + 1)) 2 else 1), arrondir(distance), arrondir(reste), secondes,
      (maintenant + secondes * 1000L) / MINUTE_MS * MINUTE_MS, horsRoute, arrive, limite,
      manoeuvres[(rang - 1).coerceAtLeast(0)].rue,
    ) to voix
  }

  private fun sortDuRond(rang: Int) = manoeuvres.getOrNull(rang)?.type == SORTIE_ROND && manoeuvres[rang - 1].type == ENTREE_ROND

  private fun franchir(rang: Int, distance: Double, vitesse: Double): String? {
    val franchie = manoeuvres[(rang - 1).coerceAtLeast(0)]
    val depart = prochaine == 0
    prochaine = rang
    annonce = Double.MAX_VALUE
    val texte = if (depart && rang == 1) franchie.avant else franchie.apres
    return texte.takeIf { it.isNotEmpty() && distance > 1.3 * seuils(vitesse).first() }
  }

  private fun annoncer(rang: Int, distance: Double, vitesse: Double, arrive: Boolean): String? {
    val manoeuvre = manoeuvres[rang]
    val derniere = rang == manoeuvres.lastIndex
    val proche = if (derniere) ARRIVEE_M else max(ECART_M, vitesse * 7)
    if (arrive || distance <= proche) {
      if (annonce == 0.0) return null
      annonce = 0.0
      return manoeuvre.avant.ifEmpty { manoeuvre.texte }
    }
    val seuil = seuils(vitesse).lastOrNull { distance <= it } ?: return null
    if (seuil >= annonce || distance < 1.8 * proche) return null
    annonce = seuil
    val alerte = manoeuvre.alerte.ifEmpty { manoeuvre.texte }
    return "Dans ${distanceParlee(distance)}, ${alerte.replaceFirstChar(Char::lowercase)}"
  }

  private fun seuils(vitesse: Double) = when {
    vitesse >= 22 -> listOf(2000.0, 700.0)
    vitesse >= 13 -> listOf(800.0)
    else -> listOf(300.0)
  }

  private fun resteS(rang: Int, distance: Double): Int {
    val ensuite = manoeuvres.drop(rang).sumOf(Manoeuvre::dureeS)
    if (rang == 0) return ensuite.roundToInt()
    val longueur = departs[rang] - departs[rang - 1]
    return (ensuite + if (longueur > 0) manoeuvres[rang - 1].dureeS * distance / longueur else 0.0).roundToInt()
  }
}

fun decrireRonds(manoeuvres: List<Manoeuvre>, trace: List<Point>): List<Manoeuvre> {
  if (manoeuvres.none { it.type == ENTREE_ROND }) return manoeuvres
  val ligne = Ligne(trace)
  val decrites = manoeuvres.toMutableList()
  manoeuvres.zipWithNext().forEachIndexed { i, (entree, sortie) ->
    if (entree.type != ENTREE_ROND || sortie.type != SORTIE_ROND || entree.sortie == 0) return@forEachIndexed
    val angle = angleDeSortie(ligne, ligne.cumul[entree.debut], ligne.cumul[sortie.debut])
    val nom = sortie.nom.takeIf { it != sortie.texte }.orEmpty()
    decrites[i] = entree.copy(nom = nom, angle = angle)
    decrites[i + 1] = sortie.copy(nom = nom, angle = angle, sortie = entree.sortie)
  }
  return decrites
}

private fun angleDeSortie(ligne: Ligne, entree: Double, sortie: Double): Int? {
  if (entree < ABORDS_M || ligne.longueur - sortie < ABORDS_M) return null
  val angle = (180 - ligne.cap(sortie + ABORDS_M) + ligne.cap(entree - ABORDS_M)).mod(360.0).roundToInt()
  val tourComplet = sortie - entree > 2 * ecart(ligne.point(entree), ligne.point(sortie))
  return if (angle in ANGLE_MIN..360 - ANGLE_MIN) angle else if (tourComplet) 360 else ANGLE_MIN
}

fun Ligne.tolerance(lieu: Double, precision: Double, cap: Int?): Double {
  val tourne = cap != null && ecartDeCap(cap.toDouble(), cap(lieu)) > ANGLE_TOURNE
  return if (tourne) max(ECART_TOURNE_M, precision) else max(ECART_M, 2 * precision)
}

private fun arrondir(metres: Double, fin: Int = 300): Int {
  val pas = if (metres >= 1000) 100 else if (metres >= fin) 50 else 10
  return (metres / pas).roundToInt() * pas
}

fun distanceParlee(metres: Double): String {
  val ronde = arrondir(metres, 100)
  if (ronde < 1000) return "$ronde mètres"
  val nombre = String.format(Locale.FRANCE, "%.1f", ronde / 1000.0).removeSuffix(",0")
  return "$nombre kilomètre${if (ronde >= 2000) "s" else ""}"
}
