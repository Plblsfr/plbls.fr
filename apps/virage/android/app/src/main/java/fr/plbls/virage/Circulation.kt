package fr.plbls.virage

import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.maplibre.geojson.Point

private const val PORTEE_SERVEUR_M = 200_000.0
private const val TRAFIC = "trafic"
private const val MEME_FERMETURE_M = 500.0

class Circulation {
  private val retard = MutableStateFlow(0)
  val retardS: StateFlow<Int> = retard.asStateFlow()
  private val fermees = MutableStateFlow(emptyList<Point>())
  val fermetures: StateFlow<List<Point>> = fermees.asStateFlow()
  var ligne: Ligne? = null
    private set
  var procheS = 0
    private set
  var parcouru = 0.0
  var confirmee = true
    private set
  val dansUnBouchon get() = reperees.any { it.bouchon && parcouru in it.debut..it.fin }
  private var route: EnRoute? = null
  private var depuis = 0L
  private var reperees = emptyList<Reperee>()
  private var loinS = 0
  private var vuM = 0.0
  private var finM = 0.0

  fun suivre(nouvelle: EnRoute?, maintenant: Long) {
    if (nouvelle === route) return
    val trajet = nouvelle?.trajet
    val trace = trajet?.trace?.takeIf { it.size > 1 }?.let(::Ligne)
    if (trajet != null && (trajet.duTelephone || trajet.bouchonsInconnus) && nouvelle.arrivee == route?.arrivee) {
      loinS = resteLoin()
      vuM = (vuM - parcouru).coerceAtLeast(0.0)
      finM -= parcouru
    } else {
      loinS = trajet?.retardS ?: 0
      vuM = 0.0
      finM = min(PORTEE_SERVEUR_M, trace?.longueur ?: 0.0)
    }
    route = nouvelle
    ligne = trace
    depuis = maintenant
    reperees = emptyList()
    confirmee = trajet?.duTelephone != true
    parcouru = 0.0
    avancer()
  }

  fun lire(recues: List<Reperee>, bulletin: Bulletin) {
    reperees = recues
    if (bulletin.recu < depuis || bulletin.horizonM <= vuM || TRAFIC in bulletin.manquantes) return
    val entrees = reperees.filter { it.debut >= vuM && it.debut < bulletin.horizonM }.sumOf { it.retardS(parcouru) }
    loinS = (resteLoin() - entrees).coerceAtLeast(0)
    vuM = bulletin.horizonM
  }

  fun confirmer(trajet: Trajet) {
    confirmee = true
    if (trajet.bouchonsInconnus) return
    finM = min(parcouru + PORTEE_SERVEUR_M, ligne?.longueur ?: 0.0)
    loinS = (trajet.retardS - reperees.filter { it.debut < vuM }.sumOf { it.retardS(parcouru) }).coerceAtLeast(0)
    avancer()
  }

  fun avancer() {
    procheS = reperees.sumOf { it.retardS(parcouru) }
    retard.value = retardJusqua(Double.MAX_VALUE)
    fermees.value = reperees.filter { it.fermee && it.debut > parcouru }.map { it.alerte.points.first() }
  }

  fun retardJusqua(metres: Double): Int {
    val (dela, proche) = reperees.filter { it.debut < metres }.partition { it.debut >= vuM }
    return proche.sumOf { it.retardS(parcouru) } + max(resteLoin(metres), dela.sumOf { it.retardS(parcouru) })
  }

  private fun resteLoin(jusqua: Double = Double.MAX_VALUE): Int {
    val (debut, fin) = max(vuM, parcouru) to min(finM, jusqua)
    return if (debut >= fin) 0 else (loinS * (fin - debut) / (finM - vuM)).roundToInt()
  }
}

fun fermetureNouvelle(fermetures: List<Point>, connues: List<Point>) =
  fermetures.any { fermee -> connues.none { ecart(it, fermee) < MEME_FERMETURE_M } }
