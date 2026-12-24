package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Test

class BandeauTest {
  @Test
  fun auDessusDeLArriveeDansLaColonneDesPanneaux() = assertEquals(PlaceBandeau(12, 104, 316), placeBandeau(340, 0))

  @Test
  fun enBasAGaucheSansPanneau() = assertEquals(PlaceBandeau(12, 32, 240), placeBandeau(0, 0))
}
