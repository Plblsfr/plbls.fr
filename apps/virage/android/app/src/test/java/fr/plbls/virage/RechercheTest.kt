package fr.plbls.virage

import java.io.IOException
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.maplibre.geojson.Point

class RechercheTest {
  private val brest = Point.fromLngLat(-4.49, 48.39)
  private val paliers = listOf(30, 100, null)
  private val adresses = lireTrouves(JSONObject(javaClass.getResource("/geocodage.json")!!.readText()))
  private val enseignes = lireEtablissements(JSONObject(javaClass.getResource("/etablissements.json")!!.readText()))

  private fun trouve(nom: String, ville: String, est: Double, commune: Boolean = false) = Trouve(Lieu(nom, ville, 48.39, -4.49 + est), ville, commune)

  private fun chercher(texte: String, adresses: List<Trouve>, parPalier: Map<Int?, List<Trouve>> = emptyMap()): Pair<List<String>, List<Int?>> {
    val demandes = mutableListOf<Int?>()
    val lieux = elargir(texte, brest, adresses, paliers) { demandes += it; parPalier[it].orEmpty() }
    return lieux.map { "${it.nom}, ${it.detail}" } to demandes
  }

  @Test
  fun litLesEtablissementsEtGardeLeMagasinPlutotQueSaPompe() {
    assertEquals("Super U" to "256 Rue de Nantes, 35136 Rennes", enseignes.first().lieu.run { nom to detail })
    val plelan = elargir("super u plélan", brest, emptyList(), paliers) { enseignes }
    assertEquals(listOf("Rue des Elfes, 35380 Plélan-le-Grand"), plelan.map { it.detail })
  }

  @Test
  fun resteAutourDeLaPosition() {
    val pres = trouve("Super U", "29200 Brest", 0.03)
    val moinsPres = trouve("Super U", "29490 Guipavas", 0.1)
    val loin = trouve("Super U", "56610 Arradon", 2.0)
    assertEquals(
      listOf("Super U, 29200 Brest", "Super U, 29490 Guipavas") to listOf(30),
      chercher("super u", listOf(loin), mapOf(30 to listOf(moinsPres, pres))),
    )
  }

  @Test
  fun elargitQuandRienNestProche() {
    val ikea = trouve("IKEA", "35740 Pacé", 2.7)
    assertEquals(listOf("IKEA, 35740 Pacé") to listOf(30, 100, null), chercher("Ikéa", emptyList(), mapOf(null to listOf(ikea))))
    val voisin = trouve("IKEA", "29000 Quimper", 0.8)
    assertEquals(listOf("IKEA, 29000 Quimper") to listOf(30, 100), chercher("ikea", listOf(ikea), mapOf(100 to listOf(voisin))))
  }

  @Test
  fun uneRecherchePreciseViseLoin() {
    val rennes = chercher("super u à rennes", emptyList(), mapOf(30 to listOf(trouve("Super U", "29200 Brest", 0.03)), null to enseignes)).first
    assertEquals(listOf("Super U, 256 Rue de Nantes, 35136 Rennes", "Super U, 7 Boulevard de l'Yser, 35200 Rennes"), rennes)
    val lyon = listOf(trouve("Rue de Lyon", "29200 Brest", 0.01), trouve("Lyonne", "56190 Ambon", 2.0), trouve("Lyon", "69001 Lyon", 9.3, commune = true))
    assertEquals(listOf("Lyon, 69001 Lyon", "Rue de Lyon, 29200 Brest"), chercher("Lyon", lyon).first)
    assertEquals(listOf("Rue de la Gare, 74000, Annecy"), chercher("12 rue de la gare annecy", adresses).first)
  }

  @Test
  fun trouveUneGareQuiNePorteQueLeNomDeSaVille() {
    val gare = lireEtablissements(
      JSONObject("""{"features":[{"geometry":{"coordinates":[-1.672,48.103]},"properties":{"osm_value":"train_station","name":"Rennes","street":"Place de la Gare","city":"Rennes","postcode":"35000"}}]}"""),
    )
    val garage = trouve("Garage de la Gare", "35000 Rennes", 2.0)
    assertEquals(
      listOf("Gare Rennes, Place de la Gare, 35000 Rennes", "Garage de la Gare, 35000 Rennes"),
      chercher("gare de Rennes", emptyList(), mapOf(null to gare + garage)).first,
    )
  }

  @Test
  fun gardeLesResultatsQuandAucunNeCorrespond() {
    assertEquals(listOf("Carrefour, 29200 Brest"), chercher("carefour", emptyList(), mapOf(30 to listOf(trouve("Carrefour", "29200 Brest", 0.02)))).first)
  }

  @Test
  fun neMontrePasDeMagasinLointainQuandLaRechercheProcheEchoue() {
    val loin = trouve("Super U", "56610 Arradon", 2.0)
    fun sansEtablissements(texte: String, adresses: List<Trouve>) = elargir(texte, brest, adresses, paliers) { null }.map { it.detail }
    assertThrows(IOException::class.java) { sansEtablissements("super u", listOf(loin)) }
    assertThrows(IOException::class.java) { sansEtablissements("super u", listOf(trouve("Super U", "29920 Névez", 1.0))) }
    assertEquals(listOf("56610 Arradon"), sansEtablissements("super u arradon", listOf(loin)))
    assertEquals(listOf("29200 Brest"), sansEtablissements("rue de siam", listOf(trouve("Rue de Siam", "29200 Brest", 0.01), trouve("Rue de Siam", "75116 Paris", 6.0))))
  }

  @Test
  fun cadreAutourDeLaPosition() {
    assertEquals("-4.90,48.12,-4.08,48.66", cadre(brest, 30))
  }
}
