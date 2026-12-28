package fr.plbls.virage

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

class TrajetsTest {
  private fun ressource(nom: String) = JSONObject(javaClass.getResource("/$nom")!!.readText())

  @Test
  fun litLesReponsesDuGeocodage() {
    val lieux = lireLieux(ressource("geocodage.json"))
    assertEquals(
      listOf("Rue de la Gare" to "74000, Annecy", "Gare d'Annecy" to "Gare voyageurs et fret, Annecy", "Annecy" to "74000, Haute-Savoie"),
      lieux.map { it.nom to it.detail },
    )
    assertEquals(listOf(Sorte.RUE, Sorte.GARE, Sorte.VILLE), lieux.map { it.sorte })
    assertEquals(45.901929, lieux[1].latitude, 1e-9)
    assertEquals(6.121243, lieux[1].longitude, 1e-9)
  }

  @Test
  fun previentQuandLeNumeroManque() {
    fun detail(numero: String?) = lireLieux(ressource("geocodage.json"), numero).first().detail
    assertEquals("74000, Annecy, n°\u00a012 introuvable, milieu de la rue", detail("12"))
    assertEquals("74000, Annecy", detail(null))
  }

  @Test
  fun nommeUnPointDeLaCarteSansLeDeplacer() {
    fun voisin(distance: Int) = lireVoisin(
      JSONObject("""{"features":[{"geometry":{"coordinates":[2.341256,48.845572]},"properties":{"_type":"address","type":"housenumber","name":"12 Rue Gay-Lussac","postcode":"75005","city":"Paris","distance":$distance}}]}"""),
      48.8456, 2.3413,
    )
    assertEquals(Lieu("12 Rue Gay-Lussac", "75005, Paris", 48.8456, 2.3413), voisin(5))
    assertNull(voisin(400))
    assertNull(lireVoisin(JSONObject("""{"features":[]}"""), 48.8, 2.3))
  }

  @Test
  fun ignoreUneReponseInvalide() {
    assertTrue(lireLieux(JSONObject("{}")).isEmpty())
    assertTrue(lireLieux(JSONObject("""{"features":[{},{"geometry":{"coordinates":["x"]},"properties":{"name":"A"}},{"geometry":{"coordinates":[6.1,45.9]},"properties":{}}]}""")).isEmpty())
  }

  @Test
  fun litLesTrajetsDEscale() {
    val (rapide, sansPeage) = lireTrajets(ressource("trajets.json"))
    assertFalse(rapide.sansPeage)
    assertTrue(sansPeage.sansPeage)
    assertEquals(590, rapide.peageCents)
    assertTrue(rapide.peageEstime)
    assertEquals(listOf("A41"), rapide.routes)
    assertEquals(listOf(3, null), listOf(rapide.radars, sansPeage.radars))
    assertEquals(3, rapide.trace.size)
    assertEquals(45.564601, rapide.trace[0].latitude(), 1e-6)
    assertEquals(5.917781, rapide.trace[0].longitude(), 1e-6)
  }

  @Test
  fun litBouchonsEtLimites() {
    val reponse = ressource("trajets.json")
    reponse.getJSONArray("trajets").getJSONObject(0).put("retard_s", 600).put("limites", JSONArray("[[0,90,true],[1,null]]"))
    val trajet = lireTrajets(reponse).first()
    assertEquals(600, trajet.totalS - trajet.dureeS)
    assertEquals(listOf(0 to Limite(90, true), 1 to Limite(null)), trajet.limites)
    assertFalse(trajet.fermeture)
  }

  @Test
  fun signaleLesBouchonsInconnus() {
    fun inconnus(trafic: String?) = ressource("trajets.json").let { reponse ->
      trafic?.let { reponse.getJSONArray("trajets").getJSONObject(0).put("trafic", JSONObject(it)) }
      lireTrajets(reponse).first().bouchonsInconnus
    }
    assertTrue(inconnus("""{"etat":"absente","active":true}"""))
    assertFalse(inconnus("""{"etat":"absente","active":false}"""))
    assertFalse(inconnus("""{"etat":"fraiche","active":true}"""))
    assertFalse(inconnus("""{"etat":"ancienne","active":true}"""))
    assertFalse(inconnus(null))
  }

  @Test
  fun signaleLesBouchonsVerifiesEnPartie() {
    fun connus(trafic: String, distance: Int = 600_000) = ressource("trajets.json").let { reponse ->
      reponse.getJSONArray("trajets").getJSONObject(0).put("distance_m", distance).put("trafic", JSONObject(trafic))
      lireTrajets(reponse).first().bouchonsConnusM
    }
    assertEquals(200_000, connus("""{"etat":"fraiche","active":true,"verifie_m":200000}"""))
    assertEquals(200_000, connus("""{"etat":"ancienne","active":true,"verifie_m":200000}"""))
    assertNull(connus("""{"etat":"fraiche","active":true,"verifie_m":149000}""", 150_000))
    assertEquals(0, connus("""{"etat":"fraiche","active":true,"verifie_m":0}"""))
    assertNull(connus("""{"etat":"fraiche","active":true}"""))
    assertNull(connus("""{"etat":"absente","active":true,"verifie_m":0}"""))
    assertNull(connus("""{"etat":"absente","active":false,"verifie_m":0}"""))
  }

  @Test
  fun lesConsignesTutoient() {
    mapOf(
      "Prenez la sortie 12." to "Prends la sortie 12.",
      "Entrez dans le rond-point et prenez la 2e sortie." to "Entre dans le rond-point et prends la 2e sortie.",
      "Quittez le rond-point dans Rue de Lyon. Continuez sur D 909." to "Quitte le rond-point dans Rue de Lyon. Continue sur D 909.",
      "Insérez-vous à gauche vers Annecy." to "Insère-toi à gauche vers Annecy.",
      "Serrez à droite. Ensuite, Vous êtes arrivé à votre destination." to "Serre à droite. Ensuite, Tu es à destination.",
      "Vous arriverez à votre destination." to "Tu arriveras à destination.",
      "Vous êtes arrivé à Maison." to "Tu es à Maison.",
      "Votre destination est sur la droite." to "Ta destination est sur la droite.",
      "Tournez à droite vers Allez-et-Cazeneuve." to "Tourne à droite vers Allez-et-Cazeneuve.",
      "Tournez à droite dans Rue Prenez." to "Tourne à droite dans Rue Prenez.",
      "" to "",
    ).forEach { (vous, tu) -> assertEquals(tu, tutoyer(vous)) }
  }

  @Test
  fun litLeNumeroDeSortieEtLesVoies() {
    fun lire(type: Int, suite: String) = lireManoeuvre(JSONObject("""{"type":$type,"debut":0,"duree_s":1,"texte":"Prenez la sortie 12.",$suite}"""), 1)
    val sortie = lire(20, """"numero":"12","panneau":"Lyon","voies":[[2,0],[32,32]]""")
    assertEquals(listOf("12", "Lyon", listOf(Voie(2, 0), Voie(32, 32))), listOf(sortie.numero, sortie.nom, sortie.voies))
    assertEquals("12" to "", lire(20, """"numero":"12"""").run { numero to nom })
    assertEquals("" to "Prends la sortie 12.", lire(27, """"numero":"12"""").run { numero to nom })
    assertEquals(emptyList<Voie>(), lire(10, """"voies":[[2,0],[64,0]]""").voies)
    assertEquals("" to emptyList<Voie>(), lire(20, """"rue":"A 75"""").run { numero to voies })
  }

  @Test
  fun transmetLesPreferencesAuxStations() {
    val corps = JSONObject().eviter(EnRoute(Lieu("Lyon", "", 45.76, 4.84), eviterPeages = true, eviterFerries = true))
    assertEquals(listOf(true, false, true), listOf("eviter_peages", "eviter_autoroutes", "eviter_ferries").map(corps::getBoolean))
  }

  @Test
  fun litEtEcritLaConsommation() {
    assertEquals(listOf(6.5, 7.0, 40.0), listOf(" 6,5", "7", "40.0").map(::lireConso))
    listOf("", "0", "40,1", "-3", "1,2,3", "abc").forEach { assertNull(lireConso(it)) }
    assertEquals(listOf("6,5", "7"), listOf(6.5, 7.0).map(::texteConso))
  }

  @Test
  fun choisitUnDetourQuiEnVautLaPeine() {
    val base = lireTrajets(ressource("trajets.json")).first().copy(dureeS = 1000)
    val bouche = base.copy(retardS = 600)
    val detour = base.copy(genre = "sans_bouchon", dureeS = 1200)
    assertEquals(detour to 400, choisirDetour(listOf(bouche, detour), 1600, false, emptyList()))
    assertNull(choisirDetour(listOf(bouche, detour), 1300, false, emptyList()))
    assertEquals(detour to -200, choisirDetour(listOf(base.copy(fermeture = true), detour), 1000, true, emptyList()))
    val inconnu = base.copy(dureeS = 1000, bouchonsInconnus = true)
    assertNull(choisirDetour(listOf(inconnu), 1600, false, emptyList()))
    assertEquals(inconnu to 600, choisirDetour(listOf(inconnu), 1600, true, emptyList()))
    assertEquals(1, meilleur(listOf(bouche, detour, base.copy(genre = "sans_peage"))))
    assertEquals(0, meilleur(emptyList()))
  }

  @Test
  fun gardeLesHuitDerniersLieux() {
    val lieux = (1..10).map { Lieu("Lieu $it", "Ville", 46.0 + it, 3.0) }.fold(emptyList<Lieu>(), ::ajouter)
    assertEquals((10 downTo 3).map { "Lieu $it" }, lieux.map(Lieu::nom))
    assertEquals("Lieu 5", ajouter(lieux, lieux[5]).first().nom)
    assertEquals(8, ajouter(lieux, lieux[5]).size)
    assertEquals(lieux, relire(ecrireLieux(lieux)))
    assertTrue(relire(null).isEmpty())
  }

  @Test
  fun nommeLesMaisonsSansDoublon() {
    val ecole = Lieu("3 Rue de l'École", "29200, Brest", 48.39, -4.48)
    val premiere = etiqueter(ecole, "Maison", emptyList())
    assertEquals("Maison" to "3 Rue de l'École, 29200, Brest", premiere.nom to premiere.detail)
    val seconde = etiqueter(ecole.copy(latitude = 47.0), "Maison", listOf(premiere))
    assertEquals("Maison 2", seconde.nom)
    assertEquals("Maison", etiqueter(ecole, "Maison", listOf(seconde)).nom)
    assertTrue(premiere.memeEndroit(ecole))
    assertFalse(seconde.memeEndroit(ecole))
  }

  @Test
  fun litLesStationsDuTrajet() {
    val (loin, pres) = lireStations(
      JSONObject(
        """{"lieux":[{"nom":"","adresse":"Rue A","ville":"Moulins","lat":46.5,"lon":3.3,"prix_mil":1689,"prix_maj_at":null,"distance_m":84000,"detour_s":170},
        {"nom":"Avia","adresse":"Aire B","ville":"Nevers","lat":47,"lon":3.1,"prix_mil":1899,"prix_maj_at":"2020-01-01T08:00:00Z","distance_m":900,"detour_s":0}]}""",
      ),
    )
    assertEquals(Lieu("Rue A", "Détour de 3\u00a0min, Moulins", 46.5, 3.3, "1,689\u00a0€", 84000, Sorte.CARBURANT), loin)
    assertEquals("Avia" to "Sans détour, Aire B, Nevers", pres.nom to pres.detail)
    assertTrue(pres.note.startsWith("Prix d’il y a "))
  }

  @Test
  fun entoureLeTrajetPourLaCarteHorsLigne() {
    val trace = listOf(Point.fromLngLat(3.0, 46.0), Point.fromLngLat(3.0, 46.05))
    val (gauche, milieu, droite) = couloir(Ligne(trace)).lineStrings()
    assertEquals(600.0, ecart(gauche.coordinates()[3], milieu.coordinates()[3]), 5.0)
    assertEquals(1200.0, ecart(gauche.coordinates()[3], droite.coordinates()[3]), 5.0)
  }

  @Test
  fun ecritDureesDistancesEtPrix() {
    assertEquals(listOf("1\u00a0min", "41\u00a0min", "1\u00a0h\u00a004", "2\u00a0h\u00a000"), listOf(10, 2460, 3840, 7190).map(::texteDuree))
    assertEquals(listOf("850\u00a0m", "1,2\u00a0km", "49\u00a0km", "1\u202f284\u00a0km"), listOf(852, 1234, 49_200, 1_284_300).map(::texteDistance))
    assertEquals("5,90\u00a0€", textePrix(590))
    assertEquals("1 h 04, 1268,40 €", prononcer("${texteDuree(3840)}, ${textePrix(126_840)}"))
  }

  @Test
  fun arronditLaPositionEnvoyeeAuGeocodage() {
    assertEquals("48.86", approche(48.860612))
  }

  @Test
  fun calculeLeDefiPkceDeLaRfc7636() {
    assertEquals("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM", defi("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"))
  }
}
