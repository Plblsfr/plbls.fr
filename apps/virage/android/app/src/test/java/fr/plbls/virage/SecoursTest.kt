package fr.plbls.virage

import java.io.File
import java.io.IOException
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

class SecoursTest {
  @get:Rule
  val temporaire = TemporaryFolder()

  private val voulues = setOf(Tuile(2, 818_660), Tuile(1, 51_305), Tuile(0, 3196))

  private fun ecrire(fichier: File): Boolean {
    fichier.parentFile!!.mkdirs()
    fichier.writeText("tuile")
    return true
  }

  private fun tuilesGardees(secours: Secours) = secours.active()!!.walk().count(File::isFile)

  @Test
  fun gardeLAncienneCarteTantQueLaNouvelleEstIncomplete() {
    val racine = temporaire.root
    val secours = Secours(racine)
    secours.completer(voulues, { "1" }) { _, _, fichier -> ecrire(fichier) }
    var recues = 0
    assertThrows(IOException::class.java) {
      secours.completer(voulues, { "2" }) { _, _, fichier -> if (recues++ < 2) ecrire(fichier) else throw IOException("coupure") }
    }
    assertEquals("1", secours.active()!!.name)
    assertEquals(3, tuilesGardees(secours))
    var reprises = 0
    Secours(racine).completer(voulues, { "2" }) { _, _, fichier -> reprises++; ecrire(fichier) }
    assertEquals(1, reprises)
    assertEquals(listOf("2"), racine.list()!!.toList())
    assertEquals(3, tuilesGardees(secours))
  }

  @Test
  fun utiliseLaPremiereCarteMemeIncomplete() {
    val secours = Secours(temporaire.root)
    var recues = 0
    assertThrows(IOException::class.java) {
      secours.completer(voulues, { "1" }) { _, _, fichier -> if (recues++ < 2) ecrire(fichier) else throw IOException("coupure") }
    }
    assertEquals("1", secours.active()!!.name)
    assertEquals(2, tuilesGardees(secours))
  }

  @Test
  fun gardeLAncienneCarteSiLaNouvelleNeCouvreRienOuChangeEnRoute() {
    val secours = Secours(temporaire.root)
    secours.completer(voulues, { "1" }) { _, _, fichier -> ecrire(fichier) }
    secours.completer(voulues, { "2" }) { _, _, _ -> false }
    assertEquals("1", secours.active()!!.name)
    val versions = mutableListOf("2", "3")
    var recues = 0
    assertThrows(IOException::class.java) {
      secours.completer(voulues, { versions.removeAt(0) }) { _, _, fichier -> recues++ == 0 && ecrire(fichier) }
    }
    assertEquals("1", secours.active()!!.name)
    secours.completer(voulues, { "3" }) { _, _, fichier -> ecrire(fichier) }
    assertEquals(listOf("3"), temporaire.root.list()!!.toList())
    assertEquals(3, tuilesGardees(secours))
  }

  @Test
  fun nommeLesTuilesCommeValhalla() {
    val utrecht = tuiles(listOf(Point.fromLngLat(5.12, 52.12)), 10.0)
    assertEquals(setOf("2/000/818/660.gph", "1/051/305.gph", "0/003/196.gph"), utrecht.map(Tuile::chemin).toSet())
  }

  @Test
  fun couvreToutLeTrajetEtSesAbords() {
    val trajet = tuilesDuTrajet(listOf(Point.fromLngLat(2.99, 46.1), Point.fromLngLat(3.9, 46.1)))
    assertEquals(5, trajet.count { it.niveau == 2 })
    assertTrue(tuiles(listOf(Point.fromLngLat(3.01, 46.1))).count { it.niveau == 2 } == 2)
  }

  @Test
  fun litUnItineraireAvecEtape() {
    fun forme(vararg latitudes: Double) = PolylineUtils.encode(latitudes.map { Point.fromLngLat(3.0, it) }, 6)
    val reponse = JSONObject(
      """{"trip":{"summary":{"length":3.2,"time":245.4},"legs":[
        {"shape":"${forme(46.0, 46.01, 46.02)}","maneuvers":[
          {"type":1,"begin_shape_index":0,"time":100,"instruction":"Conduisez vers le nord.","verbal_pre_transition_instruction":"Partez."},
          {"type":4,"begin_shape_index":2,"time":0,"instruction":"Étape."}]},
        {"shape":"${forme(46.02, 46.03)}","maneuvers":[
          {"type":20,"begin_shape_index":0,"time":145,"street_names":["A 75"],"sign":{"exit_toward_elements":[{"text":"Lyon"},{"text":"Vichy"},{"text":"Riom"}]}},
          {"type":4,"begin_shape_index":1,"time":0,"instruction":"Arrivée."}]}]}}""".replace("\\", "\\\\"),
    )
    val trajet = lireItineraire(reponse)!!
    assertEquals(HORS_RESEAU, trajet.genre)
    assertEquals(listOf(4, 3200, 245), listOf(trajet.trace.size, trajet.distanceM, trajet.dureeS))
    assertEquals(listOf(0, 2, 2, 3), trajet.manoeuvres.map(Manoeuvre::debut))
    assertEquals(listOf("Conduisez vers le nord.", "Étape.", "Lyon, Vichy", "Arrivée."), trajet.manoeuvres.map(Manoeuvre::nom))
    assertNull(lireItineraire(JSONObject("{}")))
  }
}
