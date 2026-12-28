package fr.plbls.virage

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

class AlertesTest {
  private val origine = Point.fromLngLat(3.0, 46.0)
  private val route = Ligne((0..10).map { nord(it * 1000.0) })

  private fun nord(metres: Double, est: Double = 0.0) = decaler(decaler(origine, 0.0, metres), 90.0, est)

  private fun zone(id: String, vararg points: Point) = Alerte(id, ZONE, "Zone de danger", points.toList())

  private fun point(id: String, genre: String, ou: Point, cap: Int? = null) = Alerte(id, genre, genre, listOf(ou), cap)

  @Test
  fun seulesLesAlertesDuTrajetSontReperees() {
    val reperees = reperer(
      listOf(
        point("sens", "accident", nord(4000.0, 10.0), cap = 350),
        point("contresens", "accident", nord(4000.0, -15.0), cap = 180),
        point("loin", "accident", nord(4000.0, 300.0)),
        zone("longe", nord(1500.0, 8.0), nord(3500.0, 8.0)),
        zone("coupe", nord(6000.0, -1000.0), nord(6000.0, 1000.0)),
        zone("deborde", nord(9000.0), nord(10_000.0), nord(10_000.0, 1000.0)),
        Alerte("retour", "bouchon", "Bouchon", listOf(nord(3000.0), nord(2000.0)), 180),
      ),
      route,
    )
    assertEquals(listOf("longe", "sens", "deborde"), reperees.map { it.alerte.id })
    assertEquals(1500.0, reperees[0].debut, 5.0)
    assertEquals(3500.0, reperees[0].fin, 5.0)
    assertTrue(reperer(emptyList(), route).isEmpty())
  }

  @Test
  fun uneAlerteEstAnnonceeUneFoisPuisSuivie() {
    val veille = Veille()
    val zone = Reperee(zone("z", origine), 2000.0, 4000.0)
    val bouchon = Reperee(Alerte("b", "bouchon", "Bouchon", listOf(origine), retardS = 250), 5000.0, 6000.0)
    val liste = listOf(zone, bouchon)
    assertEquals(null to null, veille.avancer(liste, -100.0, 25.0, 0))
    val (loin, rien) = veille.avancer(liste, 200.0, 25.0, 0)
    assertEquals(1800, loin?.distanceM)
    assertNull(rien)
    assertEquals("Zone de danger dans 1,5 kilomètre", veille.avancer(liste, 500.0, 25.0, 0).second)
    assertNull(veille.avancer(liste, 600.0, 25.0, 1000).second)
    val (dedans, _) = veille.avancer(liste, 3000.0, 25.0, 60_000)
    assertTrue(dedans!!.dedans)
    assertEquals(1000, dedans.resteM)
    val (apres, texte) = veille.avancer(liste, 4100.0, 25.0, 90_000)
    assertEquals("bouchon", apres?.alerte?.genre)
    assertEquals("Bouchon dans 900 mètres, 4 minutes d'attente", texte)
    assertNull(veille.avancer(liste, 6100.0, 25.0, 100_000).first)
  }

  private fun bouchon(retardS: Int, source: String = "traficolor") =
    Alerte("b", "bouchon", "Bouchon", listOf(nord(2000.0), nord(6000.0)), retardS = retardS, source = source)

  @Test
  fun leRetardFondAvecLeBouchon() {
    val devant = reperer(listOf(bouchon(1200)), route).single()
    assertEquals(listOf(1200, 1200, 600, 0), listOf(0.0, 2000.0, 4000.0, 6000.0).map(devant::retardS))
    val recalcule = reperer(listOf(bouchon(1200)), Ligne(listOf(nord(4000.0), nord(10_000.0)))).single()
    assertEquals(0.0, recalcule.debut, 5.0)
    assertEquals(600.0, recalcule.retardS(0.0).toDouble(), 10.0)
    val ponctuel = Reperee(Alerte("p", "bouchon", "Bouchon", listOf(origine), retardS = 300), 1000.0, 1000.0)
    assertEquals(listOf(300, 0), listOf(500.0, 1000.0).map(ponctuel::retardS))
  }

  @Test
  fun lesPetitsRalentissementsNeSontPasAnnonces() {
    fun annonce(alerte: Alerte, veille: Veille = Veille()) = veille.avancer(reperer(listOf(alerte), route), 1000.0, 25.0, 0).second
    val veille = Veille()
    assertNull(annonce(bouchon(60), veille))
    assertEquals("Bouchon dans 1 kilomètre, 5 minutes d'attente", annonce(bouchon(300), veille))
    assertEquals("Bouchon dans 1 kilomètre", annonce(bouchon(0, "bison_fute")))
    assertEquals("Accident dans 1 kilomètre", annonce(bouchon(0).copy(genre = "accident", titre = "Accident")))
  }

  @Test
  fun unDetourNeRepassePasParLaFermeture() {
    fun trajet(vararg points: Point) = Trajet("rapide", points.toList(), 10_000, 600, emptyList(), 0, false, 0)
    val fermee = Alerte("f", "fermeture", "Route fermée", listOf(nord(4000.0), nord(5000.0)), 0, source = "bison_fute")
    val meme = trajet(nord(0.0), nord(10_000.0))
    val autre = trajet(nord(0.0), nord(0.0, 2000.0), nord(10_000.0, 2000.0), nord(10_000.0)).copy(dureeS = 900)
    assertNull(choisirDetour(listOf(meme), 600, true, listOf(fermee)))
    assertEquals(autre to -300, choisirDetour(listOf(meme, autre), 600, true, listOf(fermee)))
    assertEquals(autre to -300, choisirDetour(listOf(meme, autre), 600, true, listOf(fermee.copy(points = listOf(nord(4000.0, 10.0))))))
    assertEquals(meme to 0, choisirDetour(listOf(meme, autre), 600, true, listOf(fermee.copy(points = listOf(nord(4000.0, 40.0))))))
    assertEquals(meme to 0, choisirDetour(listOf(meme, autre), 600, true, listOf(fermee.copy(cap = 180, points = fermee.points.reversed()))))
  }

  @Test
  fun lesZonesQuiSeSuiventNeSontPasRepetees() {
    val veille = Veille()
    val travaux = Reperee(Alerte("t", "travaux", "Travaux", listOf(origine)), 0.0, 9000.0)
    val zones = listOf(travaux, Reperee(zone("a", origine), 100.0, 2000.0), Reperee(zone("b", origine), 1800.0, 3000.0))
    assertEquals("Zone de danger dans 100 mètres", veille.avancer(zones, 0.0, 10.0, 0).second)
    assertNull(veille.avancer(zones, 1500.0, 10.0, 0).second)
    val (proche, _) = veille.avancer(zones, 1900.0, 10.0, 0)
    assertEquals(1100, proche?.resteM)
  }

  @Test
  fun deuxAccidentsEloignesSontTousDeuxAnnonces() {
    fun annonces(vararg lieux: Double): List<String> {
      val veille = Veille()
      val accidents = lieux.mapIndexed { i, m -> Reperee(Alerte("a$i", "accident", "Accident", listOf(nord(m))), m, m) }
      return (0..1500 step 30).mapNotNull { veille.avancer(accidents, it.toDouble(), 30.0, it * 33L).second }
    }
    assertEquals(listOf("Accident dans 300 mètres. Accident dans 1,4 kilomètre"), annonces(300.0, 1400.0))
    assertEquals(listOf("Accident dans 300 mètres"), annonces(300.0, 400.0))
  }

  @Test
  fun lectureDuBulletin() {
    val bulletin = lireAlertes(
      JSONObject(
        """{"type":"FeatureCollection","features":[
          {"type":"Feature","geometry":{"type":"LineString","coordinates":[[3.0,46.0],[3.0,46.01]]},
           "properties":{"id":"t-1","genre":"bouchon","titre":"Bouchon","cap":0,"retard_s":240,"source":"traficolor"}},
          {"type":"Feature","geometry":{"type":"Point","coordinates":[3.1,46.1]},
           "properties":{"id":"b-1","genre":"accident","titre":"Accident","cap":null}}],
          "sources":{"zones":{"etat":"fraiche"},"incidents":{"etat":"ancienne"},"trafic":{"etat":"absente","active":false}}}""",
      ),
      42,
    )
    assertEquals(setOf("incidents"), bulletin.manquantes)
    assertEquals(listOf(2, 1), bulletin.alertes.map { it.points.size })
    assertEquals(240, bulletin.alertes[0].retardS)
    assertEquals("traficolor", bulletin.alertes[0].source)
    assertNull(bulletin.alertes[1].cap)
    assertEquals("2.99,45.99,3.01,46.02", cadre(bulletin.alertes[0].points).texte())
  }

  @Test
  fun lieuxProches() {
    val stations = JSONObject(
      """{"lieux":[
        {"id":"1","nom":"","adresse":"1 rue A","lat":46.0,"lon":3.0,"distance_m":900,"details":{"prix_mil":{"e10":1789,"gazole":1700}}},
        {"id":"2","nom":"Avia","adresse":"2 rue B, Moulins","lat":46.0,"lon":3.0,"distance_m":2900,"details":{"prix_mil":{"e10":1689},"prix_majs":{"e10":"2020-01-01T08:00:00Z"}}}]}""",
    )
    assertEquals(listOf("1,689\u00a0€", "1,789\u00a0€"), lireProches(stations, Genre.CARBURANT, Essence.E10).map(Lieu::valeur))
    val (avia, sansMarque) = lireProches(stations, Genre.CARBURANT, Essence.E10)
    assertEquals(listOf("Avia" to "2 rue B, Moulins", "1 rue A" to ""), listOf(avia, sansMarque).map { it.nom to it.detail })
    assertEquals(listOf(true, false), listOf(avia, sansMarque).map { it.note.isNotEmpty() })
    assertEquals(listOf("1 rue A"), lireProches(stations, Genre.CARBURANT, Essence.GAZOLE).map(Lieu::nom))
    val parking = JSONObject(
      """{"lieux":[{"id":"1","nom":"Gare","adresse":"","lat":46.0,"lon":3.0,"distance_m":900,
        "details":{"places":222,"hauteur_cm":190,"gratuit":false,"tarif_1h_cents":250}}]}""",
    )
    val lu = lireProches(parking, Genre.PARKING, Essence.E10).single()
    assertEquals("222 places, 1,90\u00a0m max" to "2,50\u00a0€/h", lu.detail to lu.valeur)
    assertFalse(lu.nom.isEmpty())
  }

  @Test
  fun completeAvecLesAlertesLointaines() {
    fun alerte(id: String, latitude: Double) = Alerte(id, ZONE, "Zone de danger", listOf(Point.fromLngLat(3.0, latitude)))
    val recu = Bulletin(listOf(alerte("a", 46.1)), emptySet(), 1)
    val loin = listOf(alerte("a", 46.1), alerte("disparue", 46.2), alerte("loin", 47.0))
    assertEquals(listOf("a", "loin"), completer(recu, Cadre(2.9, 46.0, 3.1, 46.5), loin).alertes.map(Alerte::id))
  }

  @Test
  fun lesAlertesTropVieillesSontEnPanne() {
    fun recu(quand: Long) = Bulletin(emptyList(), emptySet(), quand)
    assertFalse(recu(600_000).enPanne(960_000))
    assertTrue(recu(600_000).enPanne(960_001))
    assertTrue(recu(0).enPanne(1_798_000_000_000))
  }

  @Test
  fun unFeuRougeCompteEncoreCommeDeLaConduite() {
    assertFalse(roule(0, 1_798_000_000_000))
    assertTrue(roule(600_000, 719_999))
    assertFalse(roule(600_000, 720_000))
  }

  @Test
  fun laPanneDesAlertesEstDiteUneSeuleFois() {
    val panne = Panne()
    assertEquals(listOf(null, null), listOf(panne.avancer(true, 0), panne.avancer(false, 30_000)))
    assertEquals(
      listOf(null, null, R.string.alertes_perdues_voix, null, R.string.alertes_revenues_voix, null),
      listOf(true to 40_000L, true to 99_999L, true to 100_000L, true to 500_000L, false to 510_000L, false to 520_000L).map { (enPanne, quand) -> panne.avancer(enPanne, quand) },
    )
  }

  @Test
  fun uneZoneDuSensInverseEstIgnoree() {
    fun zone(cap: Int?, vararg points: Point) = Alerte("z", ZONE, "Zone de danger", points.toList(), cap)
    assertEquals(1, reperer(listOf(zone(0, nord(2000.0), nord(4000.0))), route).size)
    assertEquals(0, reperer(listOf(zone(180, nord(4000.0), nord(2000.0))), route).size)
    assertEquals(1, reperer(listOf(zone(null, nord(4000.0), nord(2000.0))), route).size)
  }

  @Test
  fun seulesLesZonesDuSensInverseQuittentLaCarte() {
    fun zone(id: String, cap: Int?, vararg points: Point) = Alerte(id, ZONE, "Zone de danger", points.toList(), cap)
    val alertes = listOf(
      zone("sens", 0, nord(2000.0), nord(4000.0)),
      zone("inverse", 180, nord(4000.0, -15.0), nord(2000.0, -15.0)),
      zone("inconnu", null, nord(4000.0), nord(2000.0)),
      zone("ailleurs", 180, nord(4000.0, 300.0), nord(2000.0, 300.0)),
      Alerte("bouchon", "bouchon", "Bouchon", listOf(nord(3000.0), nord(2000.0)), 180),
    )
    assertEquals(setOf("inverse"), zonesContraires(alertes, route))
    assertEquals(setOf("sens"), zonesContraires(alertes, Ligne(route.points.reversed())))
    assertEquals(setOf("inverse"), zonesContraires(alertes, Ligne(listOf(nord(1500.0), nord(2300.0)))))
  }

  @Test
  fun chaqueGenreASonSigne() {
    assertEquals(Nature.ZONE_DANGER, nature(ZONE))
    assertEquals(Nature.VOIE_FERMEE, nature("voie_fermee"))
    assertEquals(Nature.OBSTACLE, nature("genre inconnu"))
    assertEquals(listOf(Nature.ZONE_DANGER), Nature.entries.filter { it.fond == R.color.zone })
  }
}
