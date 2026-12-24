package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FileVocaleTest {
  private val file = FileVocale()

  private fun suivant(maintenant: Long) = file.apply { finir() }.suivant(maintenant)

  @Test
  fun laConsigneCoupeLAlerteQuiRevientEnsuite() {
    file.ajouter(Parole.ALERTE, 0) { "zone" }
    assertEquals("zone", file.suivant(0))
    file.ajouter(Parole.ANNONCE, 500) { "dans 300 mètres" }
    assertTrue(file.occupee(500))
    file.ajouter(Parole.CONSIGNE, 1000) { "tournez" }
    assertFalse(file.occupee(1000))
    assertEquals("tournez", file.suivant(1000))
    assertEquals("zone", suivant(3000))
    assertNull(suivant(5000))
  }

  @Test
  fun jetteCeQuiAAttenduTropLongtemps() {
    file.ajouter(Parole.ALERTE, 0) { "accident" }
    assertEquals("accident", file.suivant(0))
    file.ajouter(Parole.ALERTE, 0) { "travaux" }
    assertEquals("travaux", suivant(5000))
    file.ajouter(Parole.ALERTE, 5000) { "bouchon" }
    assertNull(suivant(16_000))
  }

  @Test
  fun repartSiLeMoteurNeRepondPlus() {
    file.ajouter(Parole.ALERTE, 0) { "zone" }
    file.suivant(0)
    assertTrue(file.occupee(14_000))
    assertFalse(file.occupee(15_000))
  }

  @Test
  fun lAnnonceDerriereUneAlerteDitLaDistanceDuMoment() {
    var metres = 2000
    file.ajouter(Parole.ALERTE, 0) { "zone" }
    file.suivant(0)
    file.ajouter(Parole.ANNONCE, 500) { "dans $metres mètres" }
    metres = 1750
    assertEquals("dans 1750 mètres", suivant(7000))
  }

  @Test
  fun neDitNiUneAnnoncePerimeeNiUneAnnonceRemplacee() {
    file.ajouter(Parole.ANNONCE, 0) { "dans 2 kilomètres" }
    file.ajouter(Parole.ANNONCE, 100) { null }
    file.ajouter(Parole.ALERTE, 200) { "zone" }
    assertEquals("zone", suivant(300))
    assertNull(suivant(400))
  }

  @Test
  fun laConsigneAttendQueLeSonRevienne() {
    var passee = false
    file.ajouter(Parole.CONSIGNE, 0) { "tournez".takeUnless { passee } }
    repeat(3) {
      assertEquals("tournez", file.suivant(it * 10_000L))
      file.reporter()
      assertFalse(file.occupee(it * 10_000L))
    }
    passee = true
    assertNull(file.suivant(40_000))
  }

  @Test
  fun alertesSeulementGardeLesAlertesSansLesVirages() {
    fun dites(diction: Diction) = Parole.entries.filter(diction::dit)
    assertEquals(Parole.entries, dites(Diction.TOUT))
    assertEquals(listOf(Parole.ALERTE), dites(Diction.ALERTES))
    assertEquals(emptyList<Parole>(), dites(Diction.RIEN))
  }
}
