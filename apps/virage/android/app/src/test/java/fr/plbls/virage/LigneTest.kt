package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

class LigneTest {
  private fun trace(nombre: Int) = List(nombre) { Point.fromLngLat(it / 1000.0, 45.0) }

  @Test
  fun unTraceLongPerdDesPointsMaisGardeSesDeuxBouts() {
    val long = trace(12_345)
    val allege = alleger(long, 400)
    assertTrue(allege.size <= 401)
    assertEquals(long.first(), allege.first())
    assertEquals(long.last(), allege.last())
  }

  @Test
  fun unTraceCourtResteEntier() {
    assertEquals(trace(400), alleger(trace(400), 400))
    assertEquals(trace(2), alleger(trace(2), 400))
    assertEquals(emptyList<Point>(), alleger(emptyList(), 400))
  }
}
