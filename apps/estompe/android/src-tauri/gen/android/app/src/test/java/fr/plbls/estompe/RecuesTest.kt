package fr.plbls.estompe

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RecuesTest {
  private val paquet = "fr.plbls.estompe"

  @Test fun `une photo d'une autre app est acceptée`() {
    assertTrue(Recues.recevable("content", "media", paquet))
    assertTrue(Recues.recevable("content", "com.google.android.apps.photos.contentprovider", paquet))
  }

  @Test fun `un fichier privé de Plbls ou une autre adresse est refusé`() {
    assertFalse(Recues.recevable("content", "fr.plbls.estompe.fileprovider", paquet))
    assertFalse(Recues.recevable("content", "0@fr.plbls.estompe.fileprovider", paquet))
    assertFalse(Recues.recevable("content", null, paquet))
    assertFalse(Recues.recevable("file", "", paquet))
    assertFalse(Recues.recevable("fr.plbls.estompe", "callback", paquet))
  }

  @Test fun `seules les images passent, le type est déduit du nom si besoin`() {
    assertEquals("image/png", Recues.typeImage("capture", "image/png"))
    assertEquals("image/jpeg", Recues.typeImage("IMG_1.jpg", "image/*"))
    assertEquals("image/heic", Recues.typeImage("IMG_1.HEIC", null))
    assertNull(Recues.typeImage("film.mp4", "video/mp4"))
    assertNull(Recues.typeImage("notes.pdf", "application/pdf"))
  }
}
