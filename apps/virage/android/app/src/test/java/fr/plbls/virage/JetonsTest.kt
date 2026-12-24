package fr.plbls.virage

import java.io.IOException
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

private const val COURT_MS = 100
private const val LONG_MS = 5_000

class JetonsTest {
  private class CoffreEssai(var jeton: String? = "un") : Coffre {
    var panneLecture = false
    var panneEcriture = false
    override val plein get() = jeton != null
    override fun lire() = if (panneLecture) throw IOException("coffre") else jeton
    override fun garder(jeton: String) {
      if (!panneEcriture) this.jeton = jeton
    }
    override fun vider() {
      jeton = null
    }
  }

  private val coffre = CoffreEssai()
  private val envoyes = Collections.synchronizedList(mutableListOf<String?>())

  private fun accorde(suivant: String, dureeS: Int = 300) =
    Reponse(200, """{"access_token":"acces-$suivant","expires_in":$dureeS,"refresh_token":"$suivant"}""")

  private fun jetons(repondre: () -> Reponse) = Jetons(coffre) { champs ->
    envoyes += champs.toMap()["refresh_token"]
    repondre()
  }

  @Test
  fun respecteLeDelaiDeLAppelSansPerdreLeRenouvellement() {
    val reseau = CountDownLatch(1)
    val jetons = jetons { reseau.await(); accorde("deux") }
    val debut = System.nanoTime()
    repeat(2) { assertThrows(IOException::class.java) { jetons.acces(COURT_MS) } }
    assertTrue(TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - debut) < LONG_MS)
    reseau.countDown()
    assertEquals("acces-deux", jetons.acces(LONG_MS))
    assertEquals("deux", coffre.jeton)
    assertEquals(listOf("un"), envoyes.toList())
  }

  @Test
  fun reessaieAvecLeMemeJetonApresUneReponsePerdue() {
    var perdue = true
    val jetons = jetons { if (perdue) throw IOException("perdue") else accorde("deux") }
    assertThrows(IOException::class.java) { jetons.acces(LONG_MS) }
    assertTrue(jetons.connecte.value)
    perdue = false
    assertEquals("acces-deux", jetons.acces(LONG_MS))
    assertEquals(listOf("un", "un"), envoyes.toList())
  }

  @Test
  fun gardeLaSessionQuandLeCoffreNeSOuvrePas() {
    coffre.panneLecture = true
    val jetons = jetons { accorde("deux") }
    assertThrows(IOException::class.java) { jetons.acces(LONG_MS) }
    assertTrue(jetons.connecte.value)
    assertEquals("un", coffre.jeton)
    coffre.panneLecture = false
    assertEquals("acces-deux", jetons.acces(LONG_MS))
  }

  @Test
  fun continueAvecLeDernierJetonQuandLeCoffreRefuseDEcrire() {
    coffre.panneEcriture = true
    val suivants = ArrayDeque(listOf("deux", "trois"))
    val jetons = jetons { accorde(suivants.removeFirst(), dureeS = 0) }
    jetons.acces(LONG_MS)
    assertEquals("un", coffre.jeton)
    coffre.panneEcriture = false
    jetons.acces(LONG_MS)
    assertEquals(listOf("un", "deux"), envoyes.toList())
    assertEquals("trois", coffre.jeton)
  }

  @Test
  fun fermeLaSessionRefuseeParKeycloak() {
    val jetons = jetons { Reponse(400, "{}") }
    assertNull(jetons.acces(LONG_MS))
    assertFalse(jetons.connecte.value)
    assertNull(coffre.jeton)
  }

  @Test
  fun gardeLaSessionQuandKeycloakEstEnPanne() {
    val jetons = jetons { Reponse(503, "") }
    assertThrows(IOException::class.java) { jetons.acces(LONG_MS) }
    assertTrue(jetons.connecte.value)
    assertEquals("un", coffre.jeton)
  }

  @Test
  fun resteDeconnecteQuandUnRenouvellementFinitApres() {
    val parti = CountDownLatch(1)
    val reseau = CountDownLatch(1)
    val jetons = jetons { parti.countDown(); reseau.await(); accorde("deux") }
    assertThrows(IOException::class.java) { jetons.acces(COURT_MS) }
    parti.await()
    assertEquals("un", jetons.oublier())
    reseau.countDown()
    assertNull(jetons.acces(LONG_MS))
    assertFalse(jetons.connecte.value)
    assertNull(coffre.jeton)
  }
}
