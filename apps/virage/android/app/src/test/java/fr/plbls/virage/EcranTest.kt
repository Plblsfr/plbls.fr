package fr.plbls.virage

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class EcranTest {
  private fun couche(instant: String, latitude: Double = 48.8566, longitude: Double = 2.3522) =
    soleilCouche(latitude, longitude, Instant.parse(instant).toEpochMilli())

  @Test
  fun leSoleilSeCoucheALHeure() {
    assertFalse(couche("2026-12-24T15:55:00Z"))
    assertTrue(couche("2026-12-24T16:02:00Z"))
    assertTrue(couche("2026-12-24T07:39:00Z"))
    assertFalse(couche("2026-12-24T07:47:00Z"))
    assertFalse(couche("2026-06-21T19:54:00Z"))
    assertTrue(couche("2026-06-21T20:02:00Z"))
    assertFalse(couche("2026-12-24T16:20:00Z", latitude = 48.4, longitude = -4.5))
    assertTrue(couche("2026-12-24T16:20:00Z", latitude = 48.6, longitude = 7.75))
  }

  @Test
  fun lAutomatiqueSuitLeTelephonePuisLeSoleil() {
    assertEquals(listOf(false, true, true, true), listOf(false to false, false to true, true to false, true to true).map { (telephone, nuit) -> Apparence.AUTOMATIQUE.sombre(telephone, nuit) })
    assertFalse(Apparence.JOUR.sombre(telephone = true, nuit = true))
    assertTrue(Apparence.NUIT.sombre(telephone = false, nuit = false))
  }
}
