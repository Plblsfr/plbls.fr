package fr.plbls.virage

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
    val dites = (0..5000 step 10).mapNotNull { metres -> guide.a(metres.toDouble()).second }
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
    val dites = (1020..4000 step 30).mapNotNull { metres -> guide.a(metres.toDouble(), 30.0).second }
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
  fun ecritLesDistancesParlees() {
    assertEquals(
      listOf("80 mètres", "300 mètres", "1 kilomètre", "1,5 kilomètre", "2 kilomètres"),
      listOf(81.0, 310.0, 990.0, 1490.0, 1980.0).map(::distanceParlee),
    )
  }
}
