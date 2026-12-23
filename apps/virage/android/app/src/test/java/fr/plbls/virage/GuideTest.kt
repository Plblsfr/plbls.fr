package fr.plbls.virage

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
  fun signaleLaSortieDeRouteApresTroisPositions() {
    val guide = Guide(trajet)
    guide.a(500.0)
    val etapes = (1..3).map { guide.a(500.0, longitude = 3.002) }
    assertEquals(listOf(false, false, true), etapes.map { it.first.horsRoute })
    etapes.forEach { assertNull(it.second) }
    assertFalse(guide.a(520.0).first.horsRoute)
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

  @Test
  fun ecritLesDistancesParlees() {
    assertEquals(
      listOf("80 mètres", "300 mètres", "1 kilomètre", "1,5 kilomètre", "2 kilomètres"),
      listOf(81.0, 310.0, 990.0, 1490.0, 1980.0).map(::distanceParlee),
    )
  }
}
