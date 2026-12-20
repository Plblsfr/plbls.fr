package fr.plbls.estompe

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PelliculeTest {
  private fun local(id: String, prisLe: Long) = Local(id, "IMG_$id.jpg", "image/jpeg", 10, prisLe, false, "b", "Camera")

  @Test fun `type du fichier, déduit de l'extension si besoin`() {
    assertEquals("image/jpeg", PelliculeLogique.typeDe("a.jpg", "image/jpeg"))
    assertEquals("image/heic", PelliculeLogique.typeDe("IMG.HEIC", null))
    assertEquals("video/quicktime", PelliculeLogique.typeDe("v.MOV", "application/octet-stream"))
    assertNull(PelliculeLogique.typeDe("logo.svg", "image/svg+xml"))
    assertNull(PelliculeLogique.typeDe("notes.txt", "text/plain"))
  }

  @Test fun `les nouveautés partent de la plus récente`() {
    val l = PelliculeLogique.aEnvoyer(listOf(local("1", 100), local("2", 300), local("3", 200)), setOf("2"))
    assertEquals(listOf("3", "1"), l.map { it.id })
  }

  @Test fun `une photo disparue du téléphone est signalée, sauf si rien n'est lisible`() {
    assertEquals(listOf("2"), PelliculeLogique.disparus(setOf("1", "2"), setOf("1", "9")))
    assertTrue(PelliculeLogique.disparus(setOf("1", "2"), emptySet()).isEmpty())
  }

  @Test fun `seules les photos envoyées par ce téléphone sont effacées, une restauration annule`() {
    val envoyes = setOf("1", "2", "3")
    val r = PelliculeLogique.aEffacer(setOf("3"), listOf(
      Changement("1", "moi", true), Changement("2", "autre", true), Changement("9", "moi", true), Changement("3", "moi", false),
    ), "moi", envoyes)
    assertEquals(setOf("1"), r)
  }

  @Test fun `date ISO en UTC, absente si inconnue`() {
    assertEquals("2026-12-18T12:00:00.000Z", PelliculeLogique.dateIso(1_797_595_200_000))
    assertNull(PelliculeLogique.dateIso(0))
    assertEquals("00ff10", PelliculeLogique.hex(byteArrayOf(0, -1, 16)))
  }
}
