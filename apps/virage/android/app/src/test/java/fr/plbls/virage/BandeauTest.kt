package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Test

class BandeauTest {
  @Test
  fun auDessusDeLArriveeDansLaColonneDesPanneaux() = assertEquals(PlaceBandeau(12, 104, 316..316), placeBandeau(340, 0, 460))

  @Test
  fun enBasAGaucheSansPanneau() = assertEquals(PlaceBandeau(12, 32, 0..420), placeBandeau(0, 0, 730))

  @Test
  fun laisseLaPlaceDuCompteurSurUnPetitEcran() = assertEquals(0..316, placeBandeau(0, 0, 480).largeurs)
}
