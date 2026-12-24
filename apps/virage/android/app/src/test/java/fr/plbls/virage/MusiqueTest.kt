package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MusiqueTest {
  @Test
  fun prendLePremierLecteurQuiJoue() {
    val lectures = listOf(Ecoute(false, "En pause", "A"), Ecoute(true, " Veridis Quo ", "Daft Punk"), Ecoute(true, "Autre", "B"))
    assertEquals(Musique("Veridis Quo", "Daft Punk"), enCours(lectures))
  }

  @Test
  fun rienSansTitreNiLecture() {
    assertNull(enCours(emptyList()))
    assertNull(enCours(listOf(Ecoute(false, "En pause", "A"), Ecoute(true, " ", "B"), Ecoute(true, null, null))))
  }

  @Test
  fun garderUnTitreSansArtiste() = assertEquals(Musique("France Info", ""), enCours(listOf(Ecoute(true, "France Info", null))))
}
