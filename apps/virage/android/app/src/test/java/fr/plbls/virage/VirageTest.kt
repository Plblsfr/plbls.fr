package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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
    assertEquals("https://tiles.openfreemap.org/styles/dark", adresseStyle(true))
    assertEquals("https://tiles.openfreemap.org/styles/liberty", adresseStyle(false))
  }
}
