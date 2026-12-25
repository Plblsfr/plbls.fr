package fr.plbls.virage

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Test

class MotsTest {
  private val textes = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/values/strings.xml")).run {
    val chaines = getElementsByTagName("string")
    val pluriels = getElementsByTagName("item")
    (0 until chaines.length).map(chaines::item).filter { it.attributes.getNamedItem("translatable") == null }.associate { it.attributes.getNamedItem("name").nodeValue to it.textContent } +
      (0 until pluriels.length).map(pluriels::item).associate { "${it.parentNode.attributes.getNamedItem("name").nodeValue}/${it.attributes.getNamedItem("quantity").nodeValue}" to it.textContent }
  }

  private fun fautifs(motif: String) = textes.filterValues(Regex(motif)::containsMatchIn).keys

  @Test
  fun lesTextesSuiventLaTypographieFrancaise() {
    assertEquals("apostrophe droite", emptySet<String>(), fautifs("'"))
    assertEquals("espace sécable avant un signe", emptySet<String>(), fautifs("« | [:;!?»]"))
    assertEquals("espace sécable avant une unité", emptySet<String>(), fautifs("([0-9]|%[0-9$]*[ds]) (km|m|min|s|h|L|Mo|€|minutes?)\\b"))
    assertEquals("espace sécable dans un nombre", emptySet<String>(), fautifs("[0-9] [0-9]{3}"))
  }

  @Test
  fun unePhraseSeuleNaPasDePoint() =
    assertEquals(emptySet<String>(), fautifs("^([^.?!]|\\.(?! ))*\\.$").filterNot { it.endsWith("_voix") }.toSet())
}
