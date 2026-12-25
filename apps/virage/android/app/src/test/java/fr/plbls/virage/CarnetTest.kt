package fr.plbls.virage

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CarnetTest {
  private val lyon = Lieu("Lyon", "Rhône", 45.76, 4.84)

  @Test
  fun relitLaReprise() {
    val sansEtape = Reprise(EnRoute(lyon, eviterPeages = true, eviterFerries = true), 1_798_000_000_000, enCours = true)
    val avecEtape = Reprise(EnRoute(lyon, etape = Lieu("Station", "", 46.1, 4.7), eviterAutoroutes = true), 5)
    listOf(sansEtape, avecEtape).forEach { assertEquals(it, relireReprise(ecrireReprise(it))) }
    assertNull(relireReprise(null))
  }

  @Test
  fun relitLaSorteDUnLieu() {
    val gare = lyon.copy(sorte = Sorte.GARE)
    assertEquals(listOf(gare, lyon), relire(ecrireLieux(listOf(gare, lyon))))
    assertEquals(listOf(lyon), relire("""[{"nom":"Lyon","detail":"Rhône","lat":45.76,"lon":4.84}]"""))
  }

  @Test
  fun uneAncienneRepriseNeRepartPasSeule() {
    val ancienne = JSONObject(ecrireReprise(Reprise(EnRoute(lyon), 5, enCours = true))).apply { remove("en_cours") }
    assertEquals(false, relireReprise(ancienne.toString())?.enCours)
  }
}
