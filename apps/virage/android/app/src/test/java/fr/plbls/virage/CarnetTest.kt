package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CarnetTest {
  private val lyon = Lieu("Lyon", "Rhône", 45.76, 4.84)

  @Test
  fun relitLaReprise() {
    val sansEtape = Reprise(EnRoute(lyon, eviterPeages = true, eviterFerries = true), 1_798_000_000_000)
    val avecEtape = Reprise(EnRoute(lyon, etape = Lieu("Station", "", 46.1, 4.7), eviterAutoroutes = true), 5)
    listOf(sansEtape, avecEtape).forEach { assertEquals(it, relireReprise(ecrireReprise(it))) }
    assertNull(relireReprise(null))
  }
}
