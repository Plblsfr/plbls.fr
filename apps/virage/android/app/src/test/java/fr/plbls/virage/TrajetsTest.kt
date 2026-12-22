package fr.plbls.virage

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TrajetsTest {
  private fun ressource(nom: String) = JSONObject(javaClass.getResource("/$nom")!!.readText())

  @Test
  fun litLesReponsesDuGeocodage() {
    val lieux = lireLieux(ressource("geocodage.json"))
    assertEquals(
      listOf("Rue de la Gare" to "74000, Annecy", "Gare d'Annecy" to "Gare voyageurs et fret, Annecy", "Annecy" to "74000, Haute-Savoie"),
      lieux.map { it.nom to it.detail },
    )
    assertEquals(45.901929, lieux[1].latitude, 1e-9)
    assertEquals(6.121243, lieux[1].longitude, 1e-9)
  }

  @Test
  fun ignoreUneReponseInvalide() {
    assertTrue(lireLieux(JSONObject("{}")).isEmpty())
    assertTrue(lireLieux(JSONObject("""{"features":[{},{"geometry":{"coordinates":["x"]},"properties":{"name":"A"}},{"geometry":{"coordinates":[6.1,45.9]},"properties":{}}]}""")).isEmpty())
  }

  @Test
  fun litLesTrajetsDEscale() {
    val (rapide, sansPeage) = lireTrajets(ressource("trajets.json"))
    assertFalse(rapide.sansPeage)
    assertTrue(sansPeage.sansPeage)
    assertEquals(590, rapide.peageCents)
    assertTrue(rapide.peageEstime)
    assertEquals(listOf("A41"), rapide.routes)
    assertEquals(3, rapide.trace.size)
    assertEquals(45.564601, rapide.trace[0].latitude(), 1e-6)
    assertEquals(5.917781, rapide.trace[0].longitude(), 1e-6)
  }

  @Test
  fun ecritDureesDistancesEtPrix() {
    assertEquals(listOf("1 min", "41 min", "1 h 04", "2 h 00"), listOf(10, 2460, 3840, 7190).map(::texteDuree))
    assertEquals(listOf("850 m", "1,2 km", "49 km"), listOf(852, 1234, 49_200).map(::texteDistance))
    assertEquals("5,90 €", textePrix(590))
  }

  @Test
  fun arronditLaPositionEnvoyeeAuGeocodage() {
    assertEquals("48.86", approche(48.860612))
  }

  @Test
  fun calculeLeDefiPkceDeLaRfc7636() {
    assertEquals("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM", defi("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"))
  }
}
