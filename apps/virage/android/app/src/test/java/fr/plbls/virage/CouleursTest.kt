package fr.plbls.virage

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.math.pow
import org.junit.Assert.assertEquals
import org.junit.Test

class CouleursTest {
  private fun lire(dossier: String): Map<String, String> {
    val couleurs = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$dossier/colors.xml")).getElementsByTagName("color")
    return (0 until couleurs.length).associate { couleurs.item(it).run { attributes.getNamedItem("name").nodeValue to textContent } }
  }

  private fun clarte(couleur: String): Double {
    val (r, g, b) = couleur.removePrefix("#").chunked(2).map { it.toInt(16) / 255.0 }.map { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) }
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
  }

  private fun contraste(a: String, b: String): Double {
    val (sombre, clair) = listOf(clarte(a), clarte(b)).sorted()
    return (clair + 0.05) / (sombre + 0.05)
  }

  @Test
  fun lesTextesSeLisentLeJourEtLaNuit() {
    val jour = lire("values")
    val paires = listOf("papier", "surface", "panneau", "papier_2", "papier_3", "choix").map { "encre" to it } +
      listOf("papier", "surface", "panneau", "papier_2").map { "gris" to it } +
      listOf("papier", "surface", "panneau").map { "danger" to it } +
      listOf(
        "encre_inverse" to "encre", "encre_rouge" to "rouge", "rose_signe" to "surface", "attention" to "attention_doux", "encre_signal" to "signal",
        "encre_zone" to "zone", "gris_bandeau" to "bandeau", "encre_bandeau" to "bandeau",
      )
    val formes = listOf("contour_piste" to "surface", "encre" to "surface", "choix" to "encre")
    val illisibles = listOf("jour" to jour, "nuit" to jour + lire("values-night")).flatMap { (mode, palette) ->
      fun couleur(nom: String): String = palette.getValue(nom).let { if (it.startsWith("@color/")) couleur(it.removePrefix("@color/")) else it }
      (paires.map { it to 4.5 } + formes.map { it to 3.0 }).filter { (paire, seuil) -> contraste(couleur(paire.first), couleur(paire.second)) < seuil }
        .map { (paire, _) -> "$mode : ${paire.first} sur ${paire.second}" }
    }
    assertEquals(emptyList<String>(), illisibles)
  }

  @Test
  fun laMatiereDeLaVoitureNeChangePasLaNuit() = assertEquals(emptyList<String>(), lire("values-night").keys.filter { it.endsWith("bandeau") })
}
