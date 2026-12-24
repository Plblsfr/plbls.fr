package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Test

class ListesTest {
  private val favoris = List(8) { "favori $it" }

  @Test
  fun gardeUnePlaceAuxDerniersLieux() {
    assertEquals(listOf("favori 0", "favori 1", "favori 2", "favori 3", "gare", "port"), partager(favoris, listOf("gare", "port", "plage"), 6))
    assertEquals(favoris.take(5) + "gare", partager(favoris, listOf("gare"), 6))
    assertEquals(favoris.take(6), partager(favoris, emptyList(), 6))
    assertEquals(listOf("favori 0", "gare", "port", "plage"), partager(favoris.take(1), listOf("gare", "port", "plage"), 6))
  }
}
