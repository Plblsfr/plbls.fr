package fr.plbls.virage

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.maplibre.geojson.Point

private const val KM = 1000.0

class CirculationTest {
  private val destination = Lieu("Lyon", "", 49.0, 3.0)

  private fun nord(km: Double, est: Double = 0.0) = decaler(Point.fromLngLat(3.0, 46.0), 0.0, km * KM).let { if (est == 0.0) it else decaler(it, 90.0, est * KM) }

  private fun trajet(km: Double, retardS: Int = 0, de: Double = 0.0) =
    Trajet("rapide", (0..100).map { nord(de + (km - de) * it / 100) }, ((km - de) * KM).toInt(), 10_000, emptyList(), 0, false, 0, retardS = retardS)

  private fun bouchon(km: Double, retardS: Int, genre: String = "bouchon") =
    Reperee(Alerte("$genre-$km", genre, genre, listOf(nord(km), nord(km + 2)), retardS = retardS), km * KM, (km + 2) * KM)

  private fun bulletin(recu: Long, horizonKm: Double, manquantes: Set<String> = emptySet()) = Bulletin(emptyList(), manquantes, recu, horizonM = horizonKm * KM)

  private fun Circulation.rouler(km: Double) = apply {
    parcouru = km * KM
    avancer()
  }

  private fun depart(trajet: Trajet) = Circulation().apply { suivre(EnRoute(destination, trajet), 100) }

  @Test
  fun leRetardAnnonceAuDepartResteJusquAuBouchon() {
    val circulation = depart(trajet(300.0, 1500))
    val (proche, loin) = bouchon(20.0, 300) to bouchon(120.0, 1200)
    assertEquals(1500, circulation.retardS.value)
    circulation.lire(listOf(proche), bulletin(200, 50.0))
    assertEquals(1500, circulation.rouler(0.0).retardS.value)
    assertEquals(300, circulation.procheS)
    assertEquals(1200, circulation.rouler(30.0).retardS.value)
    circulation.lire(emptyList(), bulletin(300, 80.0))
    assertEquals(1200, circulation.rouler(31.0).retardS.value)
    circulation.rouler(75.0).lire(listOf(loin), bulletin(400, 125.0))
    assertEquals(1200, circulation.rouler(76.0).retardS.value)
    assertEquals(600, circulation.rouler(121.0).retardS.value)
    assertEquals(0, circulation.rouler(123.0).retardS.value)
  }

  @Test
  fun leRetardJusquALEtapeNeCompteQueCeQuiLaPrecede() {
    val circulation = depart(trajet(250.0, 1500))
    circulation.lire(listOf(bouchon(20.0, 300)), bulletin(200, 50.0))
    circulation.rouler(0.0)
    assertEquals(listOf(0, 300, 700, 1500), listOf(10.0, 40.0, 100.0, 240.0).map { circulation.retardJusqua(it * KM) })
  }

  @Test
  fun unBouchonDisparuEstOublieAuBoutDesDeuxCentsKilometres() {
    val circulation = depart(trajet(300.0, 1200)).rouler(100.0)
    circulation.lire(emptyList(), bulletin(200, 150.0))
    circulation.rouler(151.0).lire(emptyList(), bulletin(300, 201.0))
    assertEquals(0, circulation.rouler(151.0).retardS.value)
  }

  @Test
  fun unBouchonApparuPlusLoinQueLaLectureNEstPasCompteDeuxFois() {
    val circulation = depart(trajet(300.0, 900))
    circulation.lire(listOf(bouchon(55.0, 900)), bulletin(200, 50.0))
    assertEquals(900, circulation.rouler(0.0).retardS.value)
    circulation.lire(listOf(bouchon(55.0, 900)), bulletin(300, 60.0))
    assertEquals(900, circulation.rouler(10.0).retardS.value)
  }

  @Test
  fun lAncienBulletinOuSansTraficNeFaitPasPerdreLeRetard() {
    val circulation = depart(trajet(100.0, 600))
    circulation.lire(emptyList(), bulletin(50, 50.0))
    assertEquals(600, circulation.rouler(0.0).retardS.value)
    circulation.lire(emptyList(), bulletin(200, 50.0, setOf("trafic")))
    assertEquals(600, circulation.rouler(0.0).retardS.value)
    assertEquals(300, circulation.rouler(50.0).retardS.value)
    assertEquals(0, circulation.rouler(100.0).retardS.value)
  }

  @Test
  fun unTrajetSansBouchonsConnusGardeLeRetardLointain() {
    val circulation = depart(trajet(300.0, 1200))
    circulation.lire(emptyList(), bulletin(200, 50.0))
    circulation.rouler(10.0)
    circulation.suivre(EnRoute(destination, trajet(300.0, de = 10.0).copy(secouru = true)), 300)
    assertEquals(1200, circulation.retardS.value)
    assertFalse(circulation.confirmee)
    circulation.confirmer(trajet(300.0, 240, de = 10.0))
    assertTrue(circulation.confirmee)
    assertEquals(240, circulation.retardS.value)
    circulation.suivre(EnRoute(destination.copy(nom = "Paris", latitude = 48.8), trajet(300.0).copy(secouru = true)), 400)
    assertEquals(0, circulation.retardS.value)
    circulation.suivre(null, 0)
    assertNull(circulation.ligne)
  }

  @Test
  fun unDetourSeCompareAuTrajetSuiviMesureParLeServeur() {
    val suivi = trajet(200.0)
    val circulation = depart(suivi).rouler(20.0)
    val rapide = trajet(200.0, 1200, de = 20.0)
    val detour = Trajet("sans_bouchon", listOf(nord(20.0), nord(60.0, 5.0), nord(200.0)), 185_000, 9400, emptyList(), 0, false, 0, retardS = 1200)
    val ligne = circulation.ligne!!
    val actuel = listOf(detour, rapide).first { ligne.memeRoute(circulation.parcouru, it.trace) }
    assertEquals(rapide, actuel)
    assertNull(choisirDetour(listOf(rapide, detour), 10_000, false, emptyList()))
    assertEquals(detour to 600, choisirDetour(listOf(rapide, detour), actuel.totalS, false, emptyList()))
    assertFalse(ligne.memeRoute(20 * KM, trajet(150.0, de = 20.0).trace))
  }

  @Test
  fun seulesLesFermeturesNouvellesRelancentLaRecherche() {
    val circulation = depart(trajet(100.0))
    circulation.lire(listOf(bouchon(30.0, 0, "fermeture")), bulletin(200, 50.0))
    val connues = circulation.rouler(0.0).fermetures.value
    assertEquals(1, connues.size)
    assertTrue(fermetureNouvelle(connues, emptyList()))
    assertFalse(fermetureNouvelle(listOf(nord(30.2)), connues))
    assertTrue(fermetureNouvelle(connues + nord(60.0), connues))
    assertTrue(circulation.rouler(31.0).fermetures.value.isEmpty())
  }

  @Test
  fun laReponseTardiveDuServeurRemplaceCelleDuTelephone() = runBlocking {
    fun lent(valeur: String?, attenteMs: Long) = async { delay(attenteMs); valeur }
    assertEquals(listOf("telephone", "serveur"), relais(lent("serveur", 300), lent("telephone", 0), 50) { it }.toList())
    assertEquals(listOf("serveur"), relais(lent("serveur", 100), lent("telephone", 300), 50) { it }.toList())
    assertEquals(listOf("serveur"), relais(lent("serveur", 0), CompletableDeferred<String?>(), 300) { it }.toList())
    assertEquals(listOf("telephone"), relais(lent(null, 0), lent("telephone", 10), 300) { it }.toList())
  }

  @Test
  fun laReponseTardiveDoitPasserParLaVoiture() {
    val ligne = Ligne(trajet(10.0).trace)
    val (ici, ailleurs) = nord(0.3) to nord(0.3, 0.2)
    assertTrue(ligne.passePar(ici.latitude(), ici.longitude(), 5.0, 0))
    assertFalse(ligne.passePar(ici.latitude(), ici.longitude(), 5.0, 180))
    assertFalse(ligne.passePar(ailleurs.latitude(), ailleurs.longitude(), 5.0, 0))
  }

  @Test
  fun uneVoitureGareeNeRedemandePasDeTrajet() {
    val relances = Relances()
    assertTrue(relances.demander(0, nord(0.0)))
    assertTrue(relances.demander(20_000, nord(0.0)))
    relances.aboutir(nord(0.0))
    assertFalse(relances.demander(3_600_000, nord(0.01)))
    assertTrue(relances.demander(3_600_000, nord(0.05)))
  }
}
