package fr.plbls.virage

import java.util.Locale
import kotlin.math.max
import kotlin.math.roundToInt

private const val RETOUR_M = 50.0
private const val AVANCE_M = 1500.0
private const val ECART_M = 45.0
private const val ECARTS_AVANT_RECALCUL = 3
private const val ARRIVEE_M = 30.0
private const val MINUTE_MS = 60_000L
private const val EXCES_KMH = 5
private const val EXCES_AVANT_VOIX = 4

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
  val limite: Int? = null,
  val exces: Boolean = false,
)

class Guide(private val trajet: Trajet) {
  private val ligne = Ligne(trajet.trace)
  private val manoeuvres = trajet.manoeuvres
  private val limites = trajet.limites.map { (debut, kmh) -> ligne.cumul[debut] to kmh }
  private val departs = manoeuvres.map { ligne.cumul[it.debut] }
  var parcouru = 0.0
    private set
  private var ecarts = 0
  private var prochaine = 0
  private var annonce = Double.MAX_VALUE
  private var exces = 0
  private var limiteDite: Int? = null

  fun avancer(latitude: Double, longitude: Double, precision: Double, vitesse: Double, maintenant: Long): Pair<Guidage, String?> {
    val tolerance = max(ECART_M, 2 * precision)
    var (ecart, lieu) = ligne.projeter(latitude, longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru)
    if (ecart > tolerance) {
      val partout = ligne.projeter(latitude, longitude, 0.0, ligne.longueur, parcouru)
      ecart = partout.first
      lieu = partout.second
    }
    if (ecart <= tolerance) {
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
    val rappel = surveillerVitesse(limite, vitesse * 3.6)
    val secondes = resteS(rang, distance)
    return Guidage(
      manoeuvres[rang], manoeuvres.getOrNull(rang + 1), arrondir(distance), arrondir(reste), secondes,
      (maintenant + secondes * 1000L) / MINUTE_MS * MINUTE_MS, horsRoute, arrive, limite, exces > 0,
    ) to (voix ?: rappel.takeIf { exces >= EXCES_AVANT_VOIX && limite != limiteDite }?.also { limiteDite = limite })
  }

  private fun surveillerVitesse(limite: Int?, kmh: Double): String? {
    if (limite == null || kmh <= limite) limiteDite = null
    exces = if (limite != null && kmh > limite + EXCES_KMH) exces + 1 else 0
    return limite?.let { "Vitesse limitée à $it" }
  }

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
