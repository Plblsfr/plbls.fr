package fr.plbls.virage

import java.io.File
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
  fun embarqueLesPolicesDesStyles() {
    val assets = File("src/main/assets")
    listOf("jour", "nuit").forEach { nom ->
      val polices = Regex(""""text-font": ?\["([^"]+)"]""").findAll(File(assets, "virage-$nom.json").readText()).map { it.groupValues[1] }.toSet()
      assertEquals(setOf("InstrumentSans-Medium", "InstrumentSans-SemiBold"), polices)
      polices.forEach { assertTrue(File(assets, "polices/$it/0-255.pbf").exists()) }
    }
  }

  @Test
  fun exigeLaConnexionSaufPendantUnTrajet() {
    assertFalse(ouvert(connecte = false, trajetEnCours = false))
    assertTrue(ouvert(connecte = false, trajetEnCours = true))
    assertTrue(ouvert(connecte = true, trajetEnCours = false))
  }
}
