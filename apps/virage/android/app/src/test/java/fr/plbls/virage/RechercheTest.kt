package fr.plbls.virage

import java.io.IOException
import org.json.JSONException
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
    assertEquals(setOf(Sorte.COMMERCE, Sorte.CARBURANT), enseignes.map { it.lieu.sorte }.toSet())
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

  private fun croiserPresDeBrest(
    texte: String, proches: () -> List<Trouve> = { emptyList() }, partout: () -> List<Trouve> = { emptyList() }, magasins: (Int?) -> List<Trouve> = { emptyList() },
  ) = croiser(texte, brest, proches, partout, magasins).map { "${it.nom}, ${it.detail}" }

  @Test
  fun ditPourquoiLaRechercheEchoue() {
    val panne = { throw IOException("géocodage 503") }
    assertEquals(R.string.acces_refuse, assertThrows(Refus::class.java) { croiserPresDeBrest("super u", panne, panne) { throw Refus(R.string.acces_refuse) } }.raison)
    assertThrows(NonConnecte::class.java) { croiserPresDeBrest("super u") { throw NonConnecte() } }
    fun titre(essai: Essai<Unit>, enLigne: Boolean = true) = expliquer(essai, enLigne).titre
    assertEquals(R.string.recherche_hors_ligne, titre(Essai(raison = R.string.sans_reseau), enLigne = false))
    listOf(R.string.sans_reseau, R.string.service_indisponible).forEach { assertEquals(R.string.recherche_muette, titre(Essai(raison = it))) }
    assertEquals(Panne(R.string.recherche_refusee, R.string.trop_de_demandes), expliquer(Essai<Unit>(raison = R.string.trop_de_demandes), true))
    assertEquals(true, expliquer(Essai<Unit>(raison = R.string.connexion_requise, connexion = true), true).connexion)
  }

  @Test
  fun chercheLesEnseignesQuiCommencentParUnNombre() {
    listOf("5 à sec" to "5 à Sec", "4 murs" to "4 Murs", "3 brasseurs" to "3 Brasseurs", "24 heures" to "24 Heures", "8 à huit" to "8 à Huit").forEach { (texte, nom) ->
      val rue = trouve("Rue ${nom.substringAfterLast(' ')}", "44000 Nantes", 0.01)
      assertEquals(texte, listOf("$nom, 29200 Brest"), croiserPresDeBrest(texte, { listOf(rue) }) { listOf(trouve(nom, "29200 Brest", 0.03)) })
    }
  }

  @Test
  fun gardeLeNomDesEnseignesAChiffre() {
    assertEquals(listOf("5 à sec", "8 à huit", "5 à sec Rennes", "super u rennes"), listOf("5 à sec", "8 à huit", "5 à sec à Rennes", "super u à rennes").map(::texteMagasins))
  }

  @Test
  fun uneAdresseNumeroteeNeChercheAucunMagasin() {
    listOf("12 rue de Brest", "12 bis avenue Foch", "12ter Kerhuon", "3, Grande Rue", "7 Allée des Pins", "4 bd Gambetta").forEach { texte ->
      val adresse = trouve(texte, "29490 Guipavas", 0.1)
      assertEquals(texte, listOf("$texte, 29490 Guipavas"), croiserPresDeBrest(texte, { listOf(adresse) }) { error("magasins demandés") })
    }
  }

  @Test
  fun unLieuDitNumeroteResteTrouve() {
    val bourg = trouve("12 Le Bourg", "29860 Plabennec", 0.1)
    assertEquals(listOf("12 Le Bourg, 29860 Plabennec"), croiserPresDeBrest("12 le bourg", { listOf(bourg) }))
    val sansNumero = trouve("Kerhuon", "29670 Taulé", 0.5)
    val flous = List(9) { trouve("Kerlouan $it", "29890 Kerlouan", 0.2) }
    assertEquals("Kerhuon, 29670 Taulé", croiserPresDeBrest("12 kerhuon", { listOf(sansNumero) }) { flous }.first())
  }

  @Test
  fun gardeLesMagasinsQuandLeGeocodageEchoue() {
    val panne = { throw IOException("géocodage 503") }
    val illisible = { throw JSONException("réponse coupée") }
    val pres = trouve("Super U", "29200 Brest", 0.03)
    val ikea = trouve("IKEA", "35740 Pacé", 2.7)
    assertEquals(listOf("Super U, 29200 Brest"), croiserPresDeBrest("super u", panne, panne) { listOf(pres) })
    assertEquals(listOf("Super U, 29200 Brest"), croiserPresDeBrest("super u", partout = illisible) { listOf(pres) })
    assertEquals(listOf("IKEA, 35740 Pacé"), croiserPresDeBrest("ikea", panne, panne) { if (it == null) listOf(ikea) else emptyList() })
    assertThrows(IOException::class.java) { croiserPresDeBrest("rue de siam", panne, panne) { listOf(pres) } }
    assertThrows(IOException::class.java) { croiserPresDeBrest("12 rue de siam", panne, panne) }
  }
}
