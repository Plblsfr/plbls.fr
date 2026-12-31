package fr.plbls.taniere

import org.junit.Assert.assertEquals
import org.junit.Test

class AbsenceTest {
  @Test
  fun lEcranDitLaVraieRaison() {
    assertEquals(R.string.absente_sans_vpn_pro, explication(null, vpn = false, tailscale = true, profilPro = true))
    assertEquals(R.string.absente_sans_vpn, explication(null, vpn = false, tailscale = true, profilPro = false))
    assertEquals(R.string.absente_installer, explication(null, vpn = false, tailscale = false, profilPro = true))
    assertEquals(R.string.absente_muette, explication(null, vpn = true, tailscale = true, profilPro = true))
    assertEquals(R.string.absente_en_erreur, explication(502, vpn = true, tailscale = true, profilPro = false))
  }
}
