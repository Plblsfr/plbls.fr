package fr.plbls.virage

import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class StatistiquesTest {
  private val fin = Instant.parse("2026-12-24T10:00:00.123Z")
  private var instant = 0L

  private fun Roulage.rouler(secondes: Int, vitesse: Double, route: EnRoute? = null, bouchon: Boolean = false, nuit: Boolean = false, part: Double = 0.0) = apply {
    repeat(secondes) {
      instant += 1000
      avancer(Mesure(instant, vitesse, true, nuit, bouchon, route, part))
    }
  }

  private fun route(carburant: Int, peage: Int) =
    EnRoute(Lieu("Lyon", "", 45.7, 4.8), Trajet("rapide", emptyList(), 100_000, 3600, emptyList(), peage, true, carburant))

  @Test
  fun conduiteSansDestination() {
    val resume = Roulage("abc").rouler(601, 20.0).rouler(60, 0.0).rouler(300, 10.0, nuit = true).resume(fin)!!
    assertEquals("abc", resume.getString("id"))
    assertEquals("2026-12-24T10:00:00Z", resume.getString("fin"))
    assertTrue(resume.getBoolean("sans_destination"))
    assertEquals(14_995, resume.getInt("distance_m"))
    assertEquals(900, resume.getInt("conduite_s"))
    assertEquals(60, resume.getInt("arret_s"))
    assertEquals(300, resume.getInt("nuit_s"))
    assertEquals(900, resume.getInt("sans_pause_s"))
    assertEquals(72, resume.getInt("vitesse_max_kmh"))
  }

  @Test
  fun leResumeNeContientAucunLieu() {
    val cles = Roulage().rouler(100, 20.0, route(100, 0)).resume(fin)!!.keys().asSequence().toSet()
    assertEquals(
      setOf(
        "id", "fin", "sans_destination", "distance_m", "conduite_s", "arret_s", "bouchons_s", "nuit_s", "sans_pause_s", "vitesse_max_kmh",
        "detours", "gagne_s", "recalculs", "carburant_cents", "peage_cents",
      ),
      cles,
    )
  }

  @Test
  fun unSautDuGpsNeFaitPasLaVitesseMaximale() {
    val conduite = Roulage().rouler(60, 30.0).rouler(1, 90.0).rouler(60, 30.0)
    instant += 1000
    conduite.avancer(Mesure(instant, 80.0, sure = false))
    instant += 1000
    conduite.avancer(Mesure(instant, 80.0, sure = false))
    assertEquals(108, conduite.resume(fin)!!.getInt("vitesse_max_kmh"))
  }

  @Test
  fun unTrouDePositionsNAjouteRien() {
    val conduite = Roulage().rouler(101, 20.0)
    instant += 3_600_000
    val resume = conduite.rouler(1, 20.0).resume(fin)!!
    assertEquals(2000, resume.getInt("distance_m"))
    assertEquals(100, resume.getInt("conduite_s"))
  }

  @Test
  fun pauseEtStationnement() {
    val resume = Roulage().rouler(1201, 20.0).rouler(660, 0.0).rouler(600, 20.0).rouler(2000, 0.0).rouler(600, 20.0).rouler(900, 0.0).resume(fin)!!
    assertEquals(660, resume.getInt("arret_s"))
    assertEquals(1200, resume.getInt("sans_pause_s"))
  }

  @Test
  fun coutsAuProrataDesTrajetsSuivis() {
    val conduite = Roulage().rouler(100, 25.0, route(1000, 400), bouchon = true, part = 0.5)
    conduite.recalculer()
    conduite.detourner(420)
    conduite.detourner(-60)
    val resume = conduite.rouler(100, 25.0, route(600, 0), part = 1.0).resume(fin)!!
    assertFalse(resume.getBoolean("sans_destination"))
    assertEquals(1100, resume.getInt("carburant_cents"))
    assertEquals(200, resume.getInt("peage_cents"))
    assertEquals(99, resume.getInt("bouchons_s"))
    assertEquals(1, resume.getInt("recalculs"))
    assertEquals(2, resume.getInt("detours"))
    assertEquals(420, resume.getInt("gagne_s"))
  }

  @Test
  fun manoeuvreSurUnParkingIgnoree() = assertNull(Roulage().rouler(60, 2.0).resume(fin))

  @Test
  fun heuresDeNuit() {
    assertTrue(nuit(LocalTime.of(22, 0)))
    assertTrue(nuit(LocalTime.of(5, 59)))
    assertFalse(nuit(LocalTime.of(6, 0)))
    assertFalse(nuit(LocalTime.of(21, 59)))
  }

  @Test
  fun cheminDeChaquePeriode() {
    val (du, au) = LocalDate.of(2026, 10, 5) to LocalDate.of(2026, 11, 2)
    assertEquals("virage?period=all", cheminStats(Periode.TOTAL, du, au))
    assertEquals("virage?period=month", cheminStats(Periode.MOIS, du, au))
    assertEquals("virage?period=week", cheminStats(Periode.SEMAINE, du, au))
    assertEquals("virage?period=custom&from=2026-10-05&to=2026-11-02", cheminStats(Periode.DATES, au, du))
  }

  @Test
  fun lectureDuBilan() {
    val stats = JSONObject(
      """{"access":true,"trips":2,"trips_without_destination":1,"meters":192000,"driving_seconds":9000,"average_speed_kmh":77,"top_speed_kmh":131,
        "longest_trip_meters":180000,"fuel_cents":1450,"biggest_day":{"day":"2026-12-10","meters":180000}}""",
    )
    val groupes = lireBilan(stats)
    assertEquals(
      listOf(R.string.stats_distance to "192\u00a0km", R.string.stats_temps to "2\u00a0h\u00a030", R.string.stats_cout to "14,50\u00a0€"),
      groupes.map { it.titre to it.chiffre },
    )
    val mesures = groupes.flatMap { it.mesures }.toMap()
    assertEquals("77\u00a0km/h", mesures[R.string.stats_vitesse_moyenne])
    assertEquals("131\u00a0km/h", mesures[R.string.stats_vitesse_max])
    assertEquals("180\u00a0km\n10 déc. 2026", mesures[R.string.stats_plus_grosse_journee])
    assertFalse(R.string.stats_peages in mesures)
    assertEquals(emptyList<Groupe>(), lireBilan(JSONObject("""{"access":true,"trips":0,"average_speed_kmh":null}""")))
    assertThrows(Refus::class.java) { lireBilan(JSONObject("""{"access":false}""")) }
  }
}
