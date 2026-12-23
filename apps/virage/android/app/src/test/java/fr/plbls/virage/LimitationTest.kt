package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.maplibre.geojson.Point

class LimitationTest {
  private fun p(latitude: Double, longitude: Double = 3.0) = Point.fromLngLat(longitude, latitude)

  private fun chantier(cap: Int?) = Alerte("b-1", "limitation", "Limitation à 70 km/h", listOf(p(46.0), p(46.02)), cap, kmh = 70)

  @Test
  fun appliqueLeCodeDeLaRouteSousLaPluie() {
    val attendues = mapOf(Limite(130) to 110, Limite(110) to 100, Limite(90) to 90, Limite(90, true) to 80, Limite(80, true) to 80, Limite(50) to 50)
    attendues.forEach { (limite, kmh) -> assertEquals("$limite", kmh, retenir(limite, null, true).limite) }
    assertEquals(Vitesse(110, Motif.PLUIE), retenir(Limite(130), null, true))
    assertEquals(Vitesse(50), retenir(Limite(50), null, true))
    assertEquals(Vitesse(null), retenir(null, null, true))
  }

  @Test
  fun garderLaPlusBasse() {
    assertEquals(Vitesse(90, Motif.TEMPORAIRE), retenir(Limite(130), 90, true))
    assertEquals(Vitesse(50), retenir(Limite(50), 90, false))
    assertEquals(Vitesse(90, Motif.TEMPORAIRE), retenir(null, 90, false))
  }

  @Test
  fun limitationSeulementSurLeTronconEtDansLeSens() {
    val nord = listOf(chantier(0))
    assertEquals(70, limitationIci(nord, p(46.01), 5.0))
    assertNull(limitationIci(nord, p(46.01), 185.0))
    assertEquals(70, limitationIci(listOf(chantier(null)), p(46.01), 185.0))
    assertNull(limitationIci(listOf(chantier(null)), p(46.01), 90.0))
    assertNull(limitationIci(nord, p(46.01, 3.001), 5.0))
    assertNull(limitationIci(nord, p(46.021), 5.0))
  }

  @Test
  fun previentUneFoisParDepassement() {
    val compteur = Compteur()
    fun rouler(kmh: Double, fois: Int, vitesse: Vitesse = Vitesse(50)) = (1..fois).map { compteur.avancer(vitesse, kmh) }
    assertEquals(emptyList<String>(), rouler(54.0, 10).filter { it.first.exces || it.second != null })
    assertEquals(listOf("Vitesse limitée à 50"), rouler(60.0, 10).mapNotNull { it.second })
    rouler(45.0, 1)
    assertEquals(listOf("Vitesse limitée à 110 sous la pluie"), rouler(130.0, 5, Vitesse(110, Motif.PLUIE)).mapNotNull { it.second })
  }

  @Test
  fun leSillageGardeHuitPositionsEspacees() {
    val sillage = Sillage()
    assertEquals(1, sillage.ajouter(p(46.0))?.size)
    assertNull(sillage.ajouter(p(46.0001)))
    assertEquals(8, (1..12).map { sillage.ajouter(p(46.0 + it * 0.0003)) }.last()?.size)
    assertEquals(1, sillage.ajouter(p(46.1))?.size)
  }
}
