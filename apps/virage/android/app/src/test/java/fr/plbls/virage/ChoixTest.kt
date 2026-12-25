package fr.plbls.virage

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

class ChoixTest {
  private fun point(est: Double, nord: Double) = Point.fromLngLat(5.0 + est / 100, 45.0 + nord / 100)

  private fun trajet(genre: String, dureeS: Int, peageCents: Int, vararg trace: Point) =
    Trajet(genre, trace.toList(), 10_000, dureeS, emptyList(), peageCents, false, 1626)

  private val depart = point(0.0, 0.0)
  private val sortie = point(0.0, 1.0)
  private val arrivee = point(0.0, 5.0)
  private val rapide = trajet("rapide", 7260, 1000, depart, sortie, point(0.0, 3.0), arrivee)
  private val gratuit = trajet("sans_peage", 12_120, 0, depart, sortie, point(2.0, 2.0), point(2.0, 3.0), point(2.0, 4.0), arrivee)

  @Test
  fun ecritUnTotalEtLesEcarts() {
    assertEquals("environ 26\u00a0€", texteTotal(rapide.totalCents))
    assertEquals("moins de 1\u00a0€", texteTotal(60))
    assertEquals("+\u00a01\u00a0h\u00a021, −\u00a010\u00a0€", texteEcart(gratuit, rapide))
    assertEquals("−\u00a01\u00a0h\u00a021, +\u00a010\u00a0€", texteEcart(rapide, gratuit))
    assertEquals("−\u00a01\u00a0h\u00a021, +\u00a05\u00a0€", texteEcart(rapide.copy(peageCents = 770, carburantCents = 1343), gratuit.copy(carburantCents = 1560)))
    assertEquals("même durée", texteEcart(rapide.copy(dureeS = 7250, peageCents = 1020), rapide))
  }

  @Test
  fun poseLEcartLaOuLesTrajetsDifferent() {
    assertEquals(listOf(point(2.0, 2.0), point(2.0, 3.0), point(2.0, 4.0)), ecartee(gratuit.trace, listOf(rapide.trace)))
    assertEquals(listOf(null, Etiquette("+\u00a01\u00a0h\u00a021, −\u00a010\u00a0€", point(2.0, 3.0))), etiqueter(listOf(rapide, gratuit), 0))
    assertEquals(listOf(null), etiqueter(listOf(rapide), 0))
    assertEquals(listOf(null, null), etiqueter(listOf(rapide, rapide), 0))
  }

  @Test
  fun leDoigtChoisitLeTraceLePlusProche() {
    val trajets = listOf(rapide, gratuit)
    fun touche(est: Double, nord: Double, choisi: Int = 0) = trajetTouche(trajets, choisi, 45.0 + nord / 100, 5.0 + est / 100, 300.0)
    assertEquals(1, touche(2.1, 3.0))
    assertEquals(0, touche(0.1, 3.0))
    assertNull(touche(1.0, 3.0))
    assertEquals(listOf(0, 1), listOf(touche(0.0, 0.5), touche(0.0, 0.5, 1)))
  }

  @Test
  fun leDetourAttendUnMomentCalme() {
    assertFalse(calme(1000, 36.0, 40))
    assertTrue(calme(1500, 36.0, 40))
    assertFalse(calme(100, 0.0, 40))
    assertTrue(calme(400, 0.0, 40))
  }

  @Test
  fun leDetourCompareLesPeages() {
    val lieu = Lieu("Annecy", "", 45.9, 6.12)
    assertEquals(-1000, Proposition(EnRoute(lieu, gratuit), 900, false, rapide).ecartPeage)
    assertNull(Proposition(EnRoute(lieu, gratuit), 900, false).ecartPeage)
    assertEquals(listOf(15, 0, -3), listOf(890, 20, -170).map { Proposition(EnRoute(lieu, gratuit), it, false).minutes })
  }

  @Test
  fun ditLAgeDuPrix() {
    val midi = "2026-12-24T12:00:00Z"
    fun age(jour: Int) = agePrix(midi, LocalDate.of(2026, 12, jour))
    assertEquals(listOf("Prix d’aujourd’hui", "Prix d’hier", "Prix d’il y a 3\u00a0jours"), listOf(24, 25, 27).map(::age))
    assertEquals("", agePrix(""))
  }
}
