package fr.plbls.virage

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SignesTest {
  @Test
  fun chaqueManoeuvreASonDessin() {
    val dessins = listOf(8, 9, 10, 11, 13, 20, 23, 25, 26, 4).map { signe(it).icone }
    assertEquals(dessins, dessins.distinct())
  }

  @Test
  fun laGaucheEtLaDroiteSontDeuxDessins() {
    val paires = listOf(9 to 16, 10 to 15, 11 to 14, 18 to 19, 20 to 21, 23 to 24, 37 to 38)
    assertEquals(14, paires.flatMap { (droite, gauche) -> listOf(droite, gauche) }.map { signe(it).icone to signe(it).voiture }.distinct().size)
    paires.forEach { (droite, gauche) -> assertEquals(2, listOf(droite, gauche).map { signe(it).icone }.distinct().size) }
  }

  @Test
  fun chaqueAlerteASonSigneSaufLesFermetures() {
    val signes = (Nature.entries - Nature.VOIE_FERMEE).map(Nature::icone)
    assertEquals(signes, signes.distinct())
  }

  @Test
  fun lesIconesOntToutesLeMemeTrait() {
    val epaisseur = Regex("strokeWidth=\"([^\"]+)\"")
    val icones = File("src/main/res/drawable").listFiles { fichier -> fichier.name.startsWith("ic_") }!!.map { it.name to it.readText() }.filter { "viewportWidth=\"24\"" in it.second }
    assertTrue(icones.size > 30)
    assertEquals(emptyList<String>(), icones.filter { (_, dessin) -> epaisseur.findAll(dessin).any { it.groupValues[1] != "2" } }.map { it.first })
  }
}
