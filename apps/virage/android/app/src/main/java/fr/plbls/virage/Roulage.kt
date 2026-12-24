package fr.plbls.virage

import java.time.Instant
import java.time.LocalTime
import java.time.temporal.ChronoUnit
import java.util.UUID
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONObject

private const val TROU_MS = 10_000L
private const val STATIONNEMENT_MS = 30 * 60_000L
private const val PAUSE_MS = 10 * 60_000L
private const val COURTE_M = 200
private const val VITESSE_MAX_KMH = 300
private const val DEBUT_NUIT = 22
private const val FIN_NUIT = 6

data class Mesure(
  val instant: Long,
  val vitesse: Double,
  val sure: Boolean,
  val nuit: Boolean = false,
  val bouchon: Boolean = false,
  val route: EnRoute? = null,
  val part: Double = 0.0,
)

fun nuit(heure: LocalTime) = heure.hour !in FIN_NUIT until DEBUT_NUIT

class Roulage(private val id: String = UUID.randomUUID().toString()) {
  private var precedente: Mesure? = null
  private var distance = 0.0
  private var rouleMs = 0L
  private var arretMs = 0L
  private var immobileMs = 0L
  private var bouchonsMs = 0L
  private var nuitMs = 0L
  private var suiteMs = 0L
  private var sansPauseMs = 0L
  private var vitesseMax = 0.0
  private var destination = false
  private var detours = 0
  private var gagneS = 0
  private var recalculs = 0
  private var trajet: Trajet? = null
  private var part = 0.0
  private var carburant = 0.0
  private var peage = 0.0

  fun avancer(mesure: Mesure) {
    suivre(mesure)
    val avant = precedente
    precedente = mesure
    val duree = mesure.instant - (avant?.instant ?: return)
    if (duree !in 1..TROU_MS) return
    if (mesure.vitesse < ARRET_VITESSE) {
      immobileMs += duree
      return
    }
    reprendre()
    distance += (avant.vitesse + mesure.vitesse) / 2 * duree / 1000
    rouleMs += duree
    suiteMs += duree
    sansPauseMs = max(sansPauseMs, suiteMs)
    if (mesure.bouchon) bouchonsMs += duree
    if (mesure.nuit) nuitMs += duree
    if (avant.sure && mesure.sure) vitesseMax = max(vitesseMax, min(avant.vitesse, mesure.vitesse))
  }

  private fun reprendre() {
    if (immobileMs < STATIONNEMENT_MS) arretMs += immobileMs
    if (immobileMs >= PAUSE_MS) suiteMs = 0
    immobileMs = 0
  }

  private fun suivre(mesure: Mesure) {
    if (mesure.route != null) destination = true
    if (mesure.route?.trajet !== trajet) {
      payer()
      trajet = mesure.route?.trajet
      part = 0.0
    }
    part = max(part, mesure.part.coerceIn(0.0, 1.0))
  }

  private fun payer() {
    carburant += (trajet?.carburantCents ?: 0) * part
    peage += (trajet?.peageCents ?: 0) * part
  }

  fun detourner(gainS: Int) {
    detours++
    gagneS += gainS.coerceAtLeast(0)
  }

  fun recalculer() {
    recalculs++
  }

  fun resume(fin: Instant): JSONObject? {
    if (distance < COURTE_M) return null
    return JSONObject()
      .put("id", id)
      .put("fin", fin.truncatedTo(ChronoUnit.SECONDS).toString())
      .put("sans_destination", !destination)
      .put("distance_m", distance.roundToInt())
      .put("conduite_s", secondes(rouleMs))
      .put("arret_s", secondes(arretMs))
      .put("bouchons_s", secondes(bouchonsMs))
      .put("nuit_s", secondes(nuitMs))
      .put("sans_pause_s", secondes(sansPauseMs))
      .put("vitesse_max_kmh", (vitesseMax * 3.6).roundToInt().coerceAtMost(VITESSE_MAX_KMH))
      .put("detours", detours)
      .put("gagne_s", gagneS)
      .put("recalculs", recalculs)
      .put("carburant_cents", (carburant + (trajet?.carburantCents ?: 0) * part).roundToInt())
      .put("peage_cents", (peage + (trajet?.peageCents ?: 0) * part).roundToInt())
  }

  private fun secondes(ms: Long) = (ms / 1000.0).roundToInt()
}
