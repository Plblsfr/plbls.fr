package fr.plbls.virage

import kotlin.math.cos
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

private const val DEGRE_M = 111_195.08

class GuideTest {
  private fun nord(metres: Double) = 46.0 + metres / DEGRE_M

  private fun manoeuvre(type: Int, debut: Int, dureeS: Double, nom: String) =
    Manoeuvre(type, debut, dureeS, 0, nom, nom, "Tournez vers $nom.", "Tournez maintenant vers $nom.", "Continuez après $nom.")

  private val trajet = Trajet(
    "rapide", listOf(0.0, 1000.0, 4000.0, 5000.0).map { Point.fromLngLat(3.0, nord(it)) }, 5000, 500, emptyList(), 0, false, 0,
    listOf(manoeuvre(1, 0, 100.0, "départ"), manoeuvre(10, 1, 300.0, "A"), manoeuvre(15, 2, 100.0, "B"), manoeuvre(4, 3, 0.0, "fin")),
  )

  private fun Guide.a(metres: Double, vitesse: Double = 10.0, longitude: Double = 3.0) = avancer(nord(metres), longitude, 5.0, vitesse, 0)

  @Test
  fun annonceChaqueManoeuvreUneSeuleFois() {
    val guide = Guide(trajet)
    val dites = (0..5000 step 10).mapNotNull { metres -> guide.a(metres.toDouble()).second?.texte }
    assertEquals(
      listOf(
        "Tournez maintenant vers départ.", "Dans 300 mètres, tournez vers A.", "Tournez maintenant vers A.",
        "Continuez après A.", "Dans 300 mètres, tournez vers B.", "Tournez maintenant vers B.",
        "Continuez après B.", "Dans 300 mètres, tournez vers fin.", "Tournez maintenant vers fin.",
      ),
      dites,
    )
  }

  @Test
  fun annoncePlusTotSurAutoroute() {
    val guide = Guide(trajet)
    guide.a(1010.0, 30.0)
    val dites = (1020..4000 step 30).mapNotNull { metres -> guide.a(metres.toDouble(), 30.0).second?.texte }
    assertEquals(listOf("Dans 2 kilomètres, tournez vers B.", "Dans 650 mètres, tournez vers B.", "Tournez maintenant vers B."), dites)
  }

  @Test
  fun donneLaLimiteDuTroncon() {
    val guide = Guide(trajet.copy(limites = listOf(0 to Limite(50), 1 to Limite(null), 2 to Limite(80, true))))
    assertEquals(50, guide.a(320.0).first.limite?.kmh)
    assertNull(guide.a(1500.0).first.limite?.kmh)
    assertEquals(Limite(80, true), guide.a(4100.0).first.limite)
  }

  @Test
  fun donneLHeureALEtapeJusquALaPasser() {
    val etape = trajet.copy(manoeuvres = trajet.manoeuvres.toMutableList().also { it[2] = manoeuvre(4, 2, 100.0, "Étape") })
    val guide = Guide(etape)
    assertEquals(Passage(guide.ligne.cumul[2], 120_000), guide.a(2500.0).first.etape)
    assertNull(guide.a(4100.0).first.etape)
    assertNull(Guide(trajet).a(2500.0).first.etape)
  }

  @Test
  fun montreOuEstLaRouteARejoindre() {
    fun ecarte(metresEst: Double, cap: Int) = Guide(trajet).let { guide ->
      (1..3).map { guide.avancer(nord(2500.0), 3.0 + metresEst / (DEGRE_M * cos(Math.toRadians(46.0))), 5.0, 10.0, 0, cap) }.last().first
    }
    assertEquals(listOf(270, 90, 0, 180), listOf(ecarte(200.0, 0), ecarte(-200.0, 0), ecarte(200.0, 270), ecarte(200.0, 90)).map(Guidage::versLaRoute))
    val aRebours = ecarte(0.0, 180)
    assertEquals(listOf(true, 180), listOf(aRebours.horsRoute, aRebours.versLaRoute))
    assertNull(Guide(trajet).a(2500.0).first.versLaRoute)
  }

  @Test
  fun donneDistanceTempsEtHeure() {
    val (etape) = Guide(trajet).a(2500.0)
    assertEquals("B", etape.prochaine.nom)
    assertEquals("fin", etape.suivante?.nom)
    assertEquals(listOf(1500, 2500, 250), listOf(etape.distanceM, etape.resteM, etape.resteS))
    assertEquals(240_000, etape.heure)
    assertFalse(etape.arrive)
  }

  @Test
  fun signaleLaSortieDeRouteApresDeuxPositions() {
    val guide = Guide(trajet)
    guide.a(500.0)
    val etapes = (1..2).map { guide.a(500.0, longitude = 3.002) }
    assertEquals(listOf(false, true), etapes.map { it.first.horsRoute })
    etapes.forEach { assertNull(it.second) }
    assertFalse(guide.a(520.0).first.horsRoute)
  }

  @Test
  fun signalePlusTotUnVirageAilleurs() {
    fun ecarts(cap: Int): List<Boolean> {
      val guide = Guide(trajet)
      guide.a(500.0)
      return (1..2).map { guide.avancer(nord(500.0), 3.0004, 5.0, 10.0, 0, cap).first.horsRoute }
    }
    assertEquals(listOf(false, true), ecarts(90))
    assertEquals(listOf(false, false), ecarts(10))
  }

  @Test
  fun leTelephonePrendLaSuiteDUnServeurLent() = runBlocking {
    fun <T> lent(valeur: T, ms: Long) = async { delay(ms); valeur }
    assertEquals("serveur", auPlusVite(lent("serveur", 10), lent("telephone", 0), 300) { it })
    assertEquals("telephone", auPlusVite(lent("serveur", 5_000), lent("telephone", 10), 50) { it })
    assertEquals("telephone", auPlusVite(lent(null as String?, 0), lent("telephone", 10), 5_000) { it })
    assertEquals("serveur", auPlusVite(lent("serveur", 200), lent(null as String?, 0), 50) { it })
    assertNull(auPlusVite(lent(null as String?, 0), lent(null as String?, 0), 50) { it })
  }

  @Test
  fun arriveEnFinDeTrajet() {
    val guide = Guide(trajet)
    guide.a(4500.0)
    assertFalse(guide.a(4960.0).first.arrive)
    assertTrue(guide.a(4980.0).first.arrive)
  }

  @Test
  fun neSauteUnAllerRetour() {
    val points = listOf(0.0, 200.0, 0.0).map { Point.fromLngLat(3.0, nord(it)) }
    val guide = Guide(trajet.copy(trace = points, manoeuvres = listOf(manoeuvre(1, 0, 20.0, "départ"), manoeuvre(13, 1, 20.0, "demi-tour"), manoeuvre(4, 2, 0.0, "fin"))))
    assertEquals("demi-tour", (0..150 step 10).map { guide.a(it.toDouble()).first }.last().prochaine.nom)
  }

  private fun rond(sortie: Int, vararg suite: Pair<Double, Double>): List<Manoeuvre> {
    val points = (listOf(0.0 to -200.0, 0.0 to -20.0, 20.0 to 0.0) + suite).map { (est, nord) -> decaler(Point.fromLngLat(3.0, nord(nord)), 90.0, est) }
    val sortir = manoeuvre(27, points.lastIndex - 1, 20.0, "Rue de Siam").copy(texte = "Quittez le rond-point.")
    return decrireRonds(listOf(manoeuvre(1, 0, 20.0, "départ"), manoeuvre(26, 1, 5.0, "Rond-point").copy(sortie = sortie), sortir, manoeuvre(4, points.lastIndex, 0.0, "fin")), points)
  }

  @Test
  fun montreLaBrancheDuRondPoint() {
    val nord = arrayOf(0.0 to 20.0)
    val ouest = nord + (-20.0 to 0.0)
    val angles = listOf(rond(1, 200.0 to 0.0), rond(2, *nord, 0.0 to 200.0), rond(3, *ouest, -200.0 to 0.0), rond(4, *ouest, -5.0 to -20.0, -5.0 to -200.0)).map { it[1].angle }
    assertEquals(listOf(90, 180, 270, 360), angles)
    assertEquals(45, rond(2, 25.0 to -200.0)[1].angle)
    assertNull(rond(0, 200.0 to 0.0)[1].angle)
    assertNull(rond(1, 40.0 to 0.0)[1].angle)
  }

  @Test
  fun annonceLaSortieEtSaRue() {
    val manoeuvres = rond(2, 0.0 to 20.0, 0.0 to 200.0)
    val points = listOf(-200.0, -20.0, 0.0, 20.0, 200.0).map { Point.fromLngLat(3.0, nord(it)) }
    assertEquals(listOf("Rue de Siam" to 2, "Rue de Siam" to 2), manoeuvres.subList(1, 3).map { it.nom to it.sortie })
    val (etape) = Guide(trajet.copy(trace = points, manoeuvres = manoeuvres)).a(-150.0)
    assertEquals(listOf(26, 4), listOf(etape.prochaine.type, etape.suivante?.type))
    val sansNom = decrireRonds(manoeuvres.map { if (it.type == 27) it.copy(nom = it.texte) else it }, points)
    assertEquals("", sansNom[1].nom)
  }

  @Test
  fun montreLesVoiesAuBonMoment() {
    fun voies(type: Int, distance: Int, horsRoute: Boolean = false) =
      Guidage(manoeuvre(type, 1, 10.0, "A").copy(voies = listOf(Voie(2, 0), Voie(32, 32))), null, distance, 9000, 600, 0, horsRoute, false).voies.size
    assertEquals(listOf(2, 0), listOf(voies(20, 2000), voies(20, 2100)))
    assertEquals(listOf(2, 0), listOf(voies(10, 400), voies(10, 450)))
    assertEquals(0, voies(20, 300, horsRoute = true))
  }

  @Test
  fun dessineAuMoinsUneBrancheParVoie() {
    assertEquals(listOf(0f), branches(0).map(Branche::angle))
    assertEquals(listOf(0f), branches(512).map(Branche::angle))
    assertEquals(listOf(0f, 45f), branches(34).map(Branche::angle))
  }

  private fun Guide.rouler(positions: IntProgression, vitesse: Double, cap: Int? = null, est: Double = 0.0) =
    positions.mapIndexed { i, m -> avancer(nord(m.toDouble()), 3.0 + est / (DEGRE_M * 0.6947), 5.0, vitesse, i * 1000L, cap) }

  @Test
  fun recalculeApresUnDemiTour() {
    val guide = Guide(trajet)
    guide.rouler(1900..2000 step 20, 20.0, 0)
    val retour = guide.rouler(1980 downTo 1900 step 20, 20.0, 180)
    assertEquals(listOf(false, false, true, true, true), retour.map { it.first.horsRoute })
    assertTrue(retour.all { it.second == null })
    val sansCap = Guide(trajet).apply { rouler(1900..2000 step 20, 20.0) }
    assertFalse(sansCap.rouler(1980 downTo 1900 step 20, 1.0).any { it.first.horsRoute })
  }

  @Test
  fun suitUnAllerRetourSansRecalculer() {
    val points = listOf(0.0, 600.0, 0.0).map { Point.fromLngLat(3.0, nord(it)) }
    val guide = Guide(trajet.copy(trace = points, manoeuvres = listOf(manoeuvre(1, 0, 20.0, "départ"), manoeuvre(13, 1, 20.0, "demi-tour"), manoeuvre(4, 2, 0.0, "fin"))))
    val aller = guide.rouler(0..600 step 10, 10.0, 0)
    val retour = guide.rouler(590 downTo 0 step 10, 10.0, 180)
    assertFalse((aller + retour).any { it.first.horsRoute })
    assertTrue(retour.last().first.arrive)
  }

  private fun bretelle(): Trajet {
    val depart = Point.fromLngLat(3.0, nord(1000.0))
    val points = listOf(Point.fromLngLat(3.0, nord(0.0)), depart, decaler(depart, 10.0, 1000.0))
    val manoeuvres = listOf(manoeuvre(1, 0, 30.0, "départ"), manoeuvre(20, 1, 30.0, "sortie"), manoeuvre(4, 2, 0.0, "fin"))
    return trajet.copy(trace = points, manoeuvres = manoeuvres, limites = listOf(0 to Limite(130), 1 to Limite(70)))
  }

  @Test
  fun voitViteUneSortieRatee() {
    val etapes = Guide(bretelle()).rouler(640..1360 step 36, 36.0, 0)
    val metres = (640..1360 step 36).toList()[etapes.indexOfFirst { it.first.horsRoute }] - 1000
    assertTrue("$metres m", metres in 100..200)
    val compteur = Compteur()
    assertTrue(etapes.takeWhile { !it.first.horsRoute }.all { (g) -> compteur.avancer(Vitesse(g.limite?.kmh), 130.0, g.bretelle).second == null })
  }

  @Test
  fun resteSurLaBretelleEnVoieParallele() {
    val sortie = Guide(bretelle())
    sortie.rouler(640..1000 step 36, 36.0, 0)
    val depart = Point.fromLngLat(3.0, nord(1000.0))
    val etapes = (0..900 step 25).map { m ->
      val point = decaler(decaler(depart, 10.0, m.toDouble()), 100.0, 25.0)
      sortie.avancer(point.latitude(), point.longitude(), 5.0, 25.0, 0, 10)
    }
    assertFalse(etapes.any { it.first.horsRoute })
    assertEquals(70, etapes.last().first.limite?.kmh)
    assertFalse(etapes.last().first.bretelle)
  }

  @Test
  fun quitteLeRondPointJusteAvantLaSortie() {
    fun dites(arc: Double): List<Pair<Int, String>> {
      val points = listOf(0.0, 500.0, 500.0 + arc, 1500.0).map { Point.fromLngLat(3.0, nord(it)) }
      val manoeuvres = listOf(manoeuvre(1, 0, 20.0, "départ"), manoeuvre(26, 1, 5.0, "rond").copy(sortie = 2), manoeuvre(27, 2, 20.0, "quitter"), manoeuvre(4, 3, 0.0, "fin"))
      val guide = Guide(trajet.copy(trace = points, manoeuvres = manoeuvres))
      return (0..700 step 4).mapNotNull { m -> guide.a(m.toDouble(), 8.0).second?.let { m to it.texte } }.filter { "quitter" in it.second && "Continuez" !in it.second }
    }
    assertEquals(listOf(556 to "Tournez maintenant vers quitter."), dites(78.0))
    assertTrue(dites(31.0).isEmpty())
  }

  @Test
  fun neSeRepetePasAuFeu() {
    val guide = Guide(trajet)
    guide.rouler(500..990 step 10, 10.0)
    val hasard = java.util.Random(1)
    val arret = (1..300).map { guide.a(997.0 + 8 * hasard.nextGaussian(), 0.3) }
    assertTrue(arret.all { it.second == null && it.first.prochaine.nom == "A" })
    guide.a(1040.0)
    assertEquals("B", guide.a(1050.0).first.prochaine.nom)
    assertEquals("B", guide.a(985.0).first.prochaine.nom)
    assertEquals("A", guide.a(960.0).first.prochaine.nom)
  }

  @Test
  fun neSautePasSurUnePositionImprecise() {
    val guide = Guide(trajet)
    guide.avancer(nord(2000.0), 3.0, 5.0, 10.0, 0)
    guide.avancer(nord(2550.0), 3.0, 400.0, 10.0, 1000)
    assertEquals(2010.0, guide.parcouru, 0.1)
    guide.avancer(nord(1700.0), 3.0, 400.0, 10.0, 2000)
    assertEquals(2010.0, guide.parcouru, 0.1)
    guide.avancer(nord(2040.0), 3.0, 60.0, 10.0, 4000)
    assertEquals(2030.0, guide.parcouru, 0.1)
  }

  @Test
  fun avanceSansGpsSansRecalculerNiArriver() {
    val guide = Guide(trajet)
    guide.rouler(3700..3900 step 20, 20.0)
    val (premiere) = guide.estimer(20.0, 14_000)
    assertEquals(3980.0, guide.parcouru, 0.1)
    assertFalse(premiere.horsRoute || premiere.arrive)
    val suite = (15..200).map { guide.estimer(20.0, it * 1000L) }
    assertEquals(4900.0, guide.parcouru, 0.1)
    assertFalse(suite.any { it.first.horsRoute || it.first.arrive })
    assertFalse(suite.any { it.second?.urgente == true && "fin" in it.second!!.texte })
    assertEquals(4700.0, guide.apply { a(4700.0) }.parcouru, 0.1)
  }

  @Test
  fun annonceSansGpsMaisPasALArret() {
    val guide = Guide(trajet)
    guide.rouler(500..700 step 20, 20.0)
    val arret = (14..60).map { guide.estimer(0.0, it * 1000L) }
    assertEquals(700.0, guide.parcouru, 0.1)
    assertTrue(arret.all { it.second == null })
    assertTrue((61..90).any { guide.estimer(20.0, it * 1000L).second?.urgente == true })
  }

  @Test
  fun neDevinePasHorsDuTrajet() {
    val guide = Guide(trajet)
    guide.a(500.0)
    guide.a(520.0, longitude = 3.002)
    guide.estimer(20.0, 60_000)
    assertEquals(500.0, guide.parcouru, 0.1)
  }

  @Test
  fun attendPlusLongtempsALArretPourDireGpsPerdu() {
    assertEquals(listOf(false, true, false, true), listOf(perdu(3_000, 20.0), perdu(3_100, 20.0), perdu(9_000, 0.0), perdu(10_100, 0.0)))
  }

  @Test
  fun coupeLeTraceSansTrou() {
    val ligne = Guide(trajet).ligne
    val (fait, reste) = ligne.entre(0.0, 1500.0) to ligne.entre(1500.0, ligne.longueur)
    assertEquals(fait.last(), reste.first())
    assertEquals(ligne.longueur, Ligne(fait).longueur + Ligne(reste).longueur, 0.1)
  }

  @Test
  fun arriveQuandLaVoitureEstGareePresDuBut() {
    fun garer(reste: Double, vitesse: Double) = Guide(trajet).let { guide -> (0..130).map { guide.avancer(nord(5000 - reste), 3.0, 5.0, vitesse, it * 1000L).first.arrive } }
    assertEquals(120, garer(40.0, 0.0).indexOf(true))
    assertFalse(true in garer(40.0, 2.0))
    assertFalse(true in garer(140.0, 0.0))
  }

  @Test
  fun arriveQuandLaVoitureResteGareePlusLoin() {
    fun garer(reste: Double) = Guide(trajet).let { guide -> (0..3600).indexOfFirst { guide.avancer(nord(5000 - reste), 3.0, 5.0, 0.0, it * 1000L).first.arrive } }
    assertEquals(listOf(120, 300, 300, -1), listOf(40.0, 150.0, 290.0, 320.0).map(::garer))
  }

  @Test
  fun reditLAnnonceAvecLaDistanceDuMoment() {
    val guide = Guide(trajet)
    guide.a(1010.0, 30.0)
    val annonce = guide.a(2010.0, 30.0).second!!
    assertEquals("Dans 2 kilomètres, tournez vers B.", annonce.texte)
    guide.a(2250.0, 30.0)
    assertEquals("Dans 1,8 kilomètre, tournez vers B.", annonce.redire())
    guide.a(3700.0, 30.0)
    assertNull(annonce.redire())
    val urgente = guide.a(3800.0, 30.0).second!!
    guide.a(3950.0, 30.0)
    assertEquals("Tournez maintenant vers B.", urgente.redire())
    guide.a(4040.0, 30.0)
    assertNull(urgente.redire())
  }

  @Test
  fun neReditRienHorsDeLaRoute() {
    val guide = Guide(trajet)
    guide.a(1010.0, 30.0)
    val annonce = guide.a(2010.0, 30.0).second!!
    guide.a(2040.0, longitude = 3.002)
    assertEquals("Dans 2 kilomètres, tournez vers B.", annonce.redire())
    guide.a(2040.0, longitude = 3.002)
    assertNull(annonce.redire())
  }

  @Test
  fun gardeLaLimiteSurUneSeulePositionACote() {
    val guide = Guide(trajet.copy(limites = listOf(0 to Limite(50))))
    guide.a(500.0)
    assertEquals(50, guide.a(500.0, longitude = 3.002).first.limite?.kmh)
  }

  @Test
  fun espaceLesRecalculsInutiles() {
    val relances = Relances()
    fun ici(secondes: Int) = Point.fromLngLat(3.0, nord(10.0 * secondes))
    val lances = (0..120).filter { s -> ici(s).let { ici -> relances.demander(s * 1000L, ici).also { if (it) relances.aboutir(ici) } } }
    assertEquals(listOf(0, 17, 48, 79, 110), lances)
    assertTrue(relances.loin)
    relances.revenir()
    assertFalse(relances.loin)
    assertTrue(relances.demander(121_000, ici(0)))
    assertFalse(relances.demander(125_000, ici(0)))
  }

  @Test
  fun oublieUneEtapeDepasseeDUnKilometre() {
    assertEquals(3000.0, oubliEtape(Guide(trajet).ligne, Lieu("Station", "", nord(2000.0), 3.003)), 1.0)
  }

  @Test
  fun tutoieALArrivee() {
    val fin = decrire(listOf(manoeuvre(1, 0, 1.0, "départ"), manoeuvre(4, 1, 1.0, "Vous êtes arrivé"), manoeuvre(1, 1, 1.0, "départ"), manoeuvre(5, 3, 0.0, "Vous êtes arrivé")), trajet.trace)
    assertEquals(listOf("Étape", "Arrivée à droite"), listOf(fin[1].nom, fin[3].nom))
    assertEquals(listOf("Tu es à ton étape.", "Tu es à destination, à droite."), listOf(fin[1].avant, fin[3].avant))
    assertEquals("Tu seras à destination, à droite.", fin[3].alerte)
  }

  @Test
  fun ecritLesDistancesParlees() {
    assertEquals(
      listOf("80 mètres", "300 mètres", "1 kilomètre", "1,5 kilomètre", "2 kilomètres"),
      listOf(81.0, 310.0, 990.0, 1490.0, 1980.0).map(::distanceParlee),
    )
  }
}
