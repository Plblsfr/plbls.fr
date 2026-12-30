package fr.plbls.taniere

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AdressesTest {
  private val adresses = Adresses("https://taniere.exemple.fr/", "https://api.exemple.fr/security", "https://auth.exemple.fr/realms/default")

  @Test
  fun seulesTaniereEtLaConnexionRestentDansLAppli() {
    assertTrue(adresses.dansLAppli("https://taniere.exemple.fr/#/variables"))
    assertTrue(adresses.dansLAppli("https://api.exemple.fr/security/auth/login?redirect=x"))
    assertTrue(adresses.dansLAppli("https://AUTH.exemple.fr:443/realms/default"))
    listOf(
      "https://exemple.fr", "https://taniere.exemple.fr.pirate.fr", "https://taniere.exemple.fr@pirate.fr", "http://taniere.exemple.fr",
      "https://taniere.exemple.fr:8443", "javascript:alert(1)", "intent://x", "pas une adresse",
    ).forEach { assertFalse(it, adresses.dansLAppli(it)) }
  }

  @Test
  fun lePontNeParleQuATaniere() {
    assertEquals("https://taniere.exemple.fr", adresses.origine)
    assertTrue(adresses.deTaniere("https://taniere.exemple.fr/x"))
    assertFalse(adresses.deTaniere("https://auth.exemple.fr/"))
    assertFalse(adresses.deTaniere(null))
  }
}
