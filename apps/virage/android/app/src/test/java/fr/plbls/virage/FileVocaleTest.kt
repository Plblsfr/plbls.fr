package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FileVocaleTest {
  private val file = FileVocale()

  private fun suivant(maintenant: Long) = file.apply { finir() }.suivant(maintenant)?.texte

  @Test
  fun laConsigneCoupeLAlerteQuiRevientEnsuite() {
    file.ajouter("zone", Parole.ALERTE, 0)
    assertEquals("zone", file.suivant(0)?.texte)
    file.ajouter("dans 300 mètres", Parole.ANNONCE, 500)
    assertTrue(file.occupee(500))
    file.ajouter("tournez", Parole.CONSIGNE, 1000)
    assertFalse(file.occupee(1000))
    assertEquals("tournez", file.suivant(1000)?.texte)
    assertEquals("zone", suivant(3000))
    assertNull(suivant(5000))
  }

  @Test
  fun jetteCeQuiAAttenduTropLongtemps() {
    file.ajouter("accident", Parole.ALERTE, 0)
    assertEquals("accident", file.suivant(0)?.texte)
    file.ajouter("dans 300 mètres", Parole.ANNONCE, 0)
    file.ajouter("travaux", Parole.ALERTE, 0)
    assertEquals("travaux", suivant(5000))
    file.ajouter("bouchon", Parole.ALERTE, 5000)
    assertNull(suivant(16_000))
  }

  @Test
  fun repartSiLeMoteurNeRepondPlus() {
    file.ajouter("zone", Parole.ALERTE, 0)
    file.suivant(0)
    assertTrue(file.occupee(14_000))
    assertFalse(file.occupee(15_000))
  }
}
