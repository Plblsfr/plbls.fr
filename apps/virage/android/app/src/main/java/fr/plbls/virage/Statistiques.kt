package fr.plbls.virage

import android.content.Context
import androidx.core.content.edit
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONArray
import org.json.JSONObject

private const val CHEMIN = "virage/statistiques"
private const val EN_COURS = "en_cours"
private const val EN_ATTENTE = "en_attente"
private const val ATTENTE_MAX = 200
private const val SAUVEGARDE_MS = 60_000L
private const val RECU = 202
private const val REFUSE = 400

class Statistiques(private val virage: Virage) {
  private val memoire = virage.getSharedPreferences("statistiques", Context.MODE_PRIVATE)
  private val verrou = Mutex()
  private var sauvee = 0L
  var roulage: Roulage? = null
    private set
  val enAttente get() = file().size

  var accord: Boolean
    get() = virage.reglages[Reglage.STATISTIQUES]
    set(valeur) {
      virage.reglages[Reglage.STATISTIQUES] = valeur
      if (!valeur) oublier()
    }

  fun avancer(mesure: Mesure) {
    if (!accord) return
    val conduite = roulage ?: Roulage().also {
      terminer()
      roulage = it
      sauvee = mesure.instant
    }
    conduite.avancer(mesure)
    if (mesure.instant - sauvee < SAUVEGARDE_MS) return
    sauvee = mesure.instant
    sauver(conduite)
  }

  fun finir() {
    roulage?.let(::sauver)
    roulage = null
    terminer()
    if (accord) virage.portee.launch { envoyer() }
  }

  private fun sauver(conduite: Roulage) = conduite.resume(Instant.now())?.let { memoire.edit { putString(EN_COURS, it.toString()) } }

  private fun terminer() {
    val finie = memoire.getString(EN_COURS, null) ?: return
    garder((file() + JSONObject(finie)).takeLast(ATTENTE_MAX))
    memoire.edit { remove(EN_COURS) }
  }

  private fun file(): List<JSONObject> = JSONArray(memoire.getString(EN_ATTENTE, "[]")).objets()

  private fun garder(conduites: List<JSONObject>) = memoire.edit { putString(EN_ATTENTE, JSONArray(conduites).toString()) }

  suspend fun envoyer() = verrou.withLock { vider() }

  private suspend fun vider() {
    while (accord) {
      val conduite = file().firstOrNull() ?: return
      val statut = tenter { statutEscale(virage.session, "POST", CHEMIN, conduite.toString()) }.valeur
      if (statut != RECU && statut != REFUSE) return
      garder(file().filter { it.getString("id") != conduite.getString("id") })
    }
  }

  suspend fun effacer(): Boolean = verrou.withLock {
    val efface = tenter { statutEscale(virage.session, "DELETE", CHEMIN) }.valeur == RECU
    if (efface) garder(emptyList())
    efface
  }

  private fun oublier() {
    roulage = null
    memoire.edit { clear() }
  }
}

suspend fun Virage.compter() {
  positions.collect { position ->
    val route = enRoute.value
    val longueur = circulation.ligne?.longueur ?: 0.0
    statistiques.avancer(
      Mesure(
        instant = position.elapsedRealtimeNanos / 1_000_000,
        vitesse = position.speed.toDouble(),
        sure = !position.estimee && position.hasSpeed() && position.accuracy <= IMPRECIS_M,
        nuit = nuit(LocalTime.now()),
        bouchon = circulation.dansUnBouchon,
        route = route,
        part = when {
          guidage.value?.arrive == true -> 1.0
          longueur > 0 -> parcouru / longueur
          else -> 0.0
        },
      ),
    )
  }
}

enum class Periode(val titre: Int, val code: String) {
  TOTAL(R.string.periode_total, "all"),
  MOIS(R.string.periode_mois, "month"),
  SEMAINE(R.string.periode_semaine, "week"),
  DATES(R.string.periode_dates, "custom"),
}

fun cheminStats(periode: Periode, du: LocalDate, au: LocalDate) =
  "virage?period=${periode.code}" + if (periode == Periode.DATES) "&from=${minOf(du, au)}&to=${maxOf(du, au)}" else ""

data class Groupe(val titre: Int, val chiffre: String, val mesures: List<Pair<Int, String>>)

fun lireBilan(stats: JSONObject): List<Groupe> {
  fun n(cle: String) = if (stats.isNull(cle)) 0 else stats.getInt(cle)
  if (!stats.getBoolean("access")) throw Refus(R.string.acces_refuse)
  if (n("trips") == 0) return emptyList()
  val journee = stats.optJSONObject("biggest_day")?.takeIf { it.getInt("meters") < n("meters") }
  fun mesure(titre: Int, cle: String, texte: (Int) -> String) = n(cle).takeIf { it > 0 }?.let { titre to texte(it) }
  fun groupe(titre: Int, total: Int, texte: (Int) -> String, vararg mesures: Pair<Int, String>?) =
    Groupe(titre, texte(total), listOfNotNull(*mesures)).takeIf { total > 0 }
  return listOfNotNull(
    groupe(
      R.string.stats_distance, n("meters"), ::texteDistance,
      mesure(R.string.stats_trajets, "trips", ::texteNombre),
      mesure(R.string.stats_sans_destination, "trips_without_destination", ::texteNombre),
      if (n("trips") > 1) mesure(R.string.stats_plus_long, "longest_trip_meters", ::texteDistance) else null,
      journee?.let { R.string.stats_plus_grosse_journee to "${texteDistance(it.getInt("meters"))}\n${texteJour(LocalDate.parse(it.getString("day")))}" },
      mesure(R.string.stats_vitesse_moyenne, "average_speed_kmh") { "$it\u00a0km/h" },
      mesure(R.string.stats_vitesse_max, "top_speed_kmh") { "$it\u00a0km/h" },
    ),
    groupe(
      R.string.stats_temps, n("driving_seconds"), ::texteDuree,
      mesure(R.string.stats_a_l_arret, "stopped_seconds", ::texteDuree),
      mesure(R.string.stats_bouchons, "traffic_seconds", ::texteDuree),
      mesure(R.string.stats_nuit, "night_seconds", ::texteDuree),
      mesure(R.string.stats_sans_pause, "longest_drive_seconds", ::texteDuree),
      mesure(R.string.stats_gagne, "saved_seconds", ::texteDuree),
      mesure(R.string.stats_detours, "detours", ::texteNombre),
      mesure(R.string.stats_recalculs, "reroutes", ::texteNombre),
    ),
    groupe(
      R.string.stats_cout, n("fuel_cents") + n("toll_cents"), ::textePrix,
      mesure(R.string.stats_carburant, "fuel_cents", ::textePrix),
      mesure(R.string.stats_peages, "toll_cents", ::textePrix),
    ),
  )
}

fun texteJour(jour: LocalDate): String = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.FRANCE).format(jour)
