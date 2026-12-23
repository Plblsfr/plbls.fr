package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VirageTest {
  @Test
  fun choisitLaPositionFusionneeSinonLeGps() {
    assertEquals("fused", fournisseur(listOf("gps", "fused"), 33))
    assertEquals("gps", fournisseur(listOf("gps", "network"), 33))
    assertEquals("gps", fournisseur(listOf("gps", "fused"), 30))
    assertNull(fournisseur(listOf("passive"), 33))
  }

  @Test
  fun choisitLeStyleSelonLeTheme() {
    assertEquals("asset://virage-nuit.json", adresseStyle(true))
    assertEquals("asset://virage-jour.json", adresseStyle(false))
  }

  @Test
  fun exigeLaConnexionSaufPendantUnTrajet() {
    assertFalse(ouvert(connecte = false, trajetEnCours = false))
    assertTrue(ouvert(connecte = false, trajetEnCours = true))
    assertTrue(ouvert(connecte = true, trajetEnCours = false))
  }
}
