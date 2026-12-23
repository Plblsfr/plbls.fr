package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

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
  fun voitPlusLoinQuandLaVoitureVaVite() {
    val droit = Ligne(listOf(0.0, 5000.0).map { Point.fromLngLat(3.0, 46.0 + it / 111_195) })
    fun zoom(kmh: Double, distanceM: Int, zone: Zone, hauteur: Int, densite: Float): Double {
      val devant = suite(droit, 0.0, distanceM, Horizon().voir(kmh / 3.6))
      if (distanceM > 1000 && kmh >= 130) assertTrue("${devant.last()}", devant.last().second / (kmh / 3.6) >= 21)
      return cadrer(devant, zone, hauteur, 46.0, densite).zoom
    }
    listOf(Triple(zone, 600, 1.5f), Triple(Zone(320, 0, 720, 480), 480, 1f), Triple(Zone(0, 550, 1080, 1950), 2400, 2.625f), Triple(Zone(900, 60, 2400, 1080), 1080, 2.625f)).forEach { (zone, hauteur, densite) ->
      val (ville, rapide, sortie) = listOf(zoom(50.0, 3000, zone, hauteur, densite), zoom(130.0, 3000, zone, hauteur, densite), zoom(130.0, 200, zone, hauteur, densite))
      assertTrue("$ville $rapide $sortie", rapide > 15 && rapide < ville && sortie > rapide)
    }
  }

  @Test
  fun neBattPasQuandLaVitesseVarieUnPeu() {
    val horizon = Horizon()
    assertEquals(listOf(500.0, 726.0, 726.0, 726.0, 900.0, 500.0), listOf(10.0, 33.0, 35.0, 31.0, 50.0, 10.0).map(horizon::voir))
  }

  @Test
  fun posePourLaCameraLaVoitureAuBonEndroit() {
    val (gauche, haut, droite, bas) = Vue(16.0, 960.0, 465.0).marges(1200, 600)
    assertEquals(listOf(960.0, 465.0), listOf((gauche + 1200 - droite) / 2, (haut + 600 - bas) / 2))
  }
}
