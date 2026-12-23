package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CadrageTest {
  private val zone = Zone(498, 0, 1090, 600)

  private fun vue(vararg suite: Pair<Double, Double>) = cadrer(suite.toList(), zone, 600, 48.4, 1.5f)

  @Test
  fun resteProcheEtCentreToutDroit() {
    assertEquals(Vue(ZOOM_GUIDE, 794.0, 468.0), vue(0.0 to 0.0, 0.0 to 200.0))
  }

  @Test
  fun sEcarteDuVirage() {
    val gauche = vue(0.0 to 0.0, 0.0 to 150.0, -150.0 to 180.0)
    val droite = vue(0.0 to 0.0, 0.0 to 150.0, 150.0 to 180.0)
    assertTrue(gauche.x > 810 && droite.x < 780)
    assertTrue(gauche.zoom <= ZOOM_GUIDE)
  }

  @Test
  fun reculeSansSortirDeLaZone() {
    val loin = vue(0.0 to 0.0, -2000.0 to 300.0, 2000.0 to 300.0)
    assertEquals(15.0, loin.zoom, 0.0)
    assertTrue(loin.x in 498.0..1090.0)
  }

  @Test
  fun posePourLaCameraLaVoitureAuBonEndroit() {
    val (gauche, haut, droite, bas) = Vue(16.0, 960.0, 465.0).marges(1200, 600)
    assertEquals(listOf(960.0, 465.0), listOf((gauche + 1200 - droite) / 2, (haut + 600 - bas) / 2))
  }
}
