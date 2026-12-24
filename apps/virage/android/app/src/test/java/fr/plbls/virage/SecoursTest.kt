package fr.plbls.virage

import java.io.File
import java.io.IOException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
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

  private fun ouvrir() = CarteGardee(temporaire.root) { it() }

  private fun tuilesGardees(carte: CarteGardee) = carte.active()!!.walk().count(File::isFile)

  @Test
  fun gardeLAncienneCarteTantQueLaNouvelleEstIncomplete() {
    val carte = ouvrir()
    carte.completer(voulues, { "1" }) { _, _, fichier -> ecrire(fichier) }
    var recues = 0
    assertThrows(IOException::class.java) {
      carte.completer(voulues, { "2" }) { _, _, fichier -> if (recues++ < 2) ecrire(fichier) else throw IOException("coupure") }
    }
    assertEquals("1", carte.active()!!.name)
    assertEquals(3, tuilesGardees(carte))
    var reprises = 0
    ouvrir().completer(voulues, { "2" }) { _, _, fichier -> reprises++; ecrire(fichier) }
    assertEquals(1, reprises)
    assertEquals(listOf("2"), temporaire.root.list()!!.toList())
    assertEquals(3, tuilesGardees(carte))
  }

  @Test
  fun utiliseLaPremiereCarteMemeIncomplete() {
    val carte = ouvrir()
    var recues = 0
    assertThrows(IOException::class.java) {
      carte.completer(voulues, { "1" }) { _, _, fichier -> if (recues++ < 2) ecrire(fichier) else throw IOException("coupure") }
    }
    assertEquals("1", carte.active()!!.name)
    assertEquals(2, tuilesGardees(carte))
  }

  @Test
  fun gardeLAncienneCarteSiLaNouvelleNeCouvreRienOuChangeEnRoute() {
    val carte = ouvrir()
    carte.completer(voulues, { "1" }) { _, _, fichier -> ecrire(fichier) }
    carte.completer(voulues, { "2" }) { _, _, _ -> false }
    assertEquals("1", carte.active()!!.name)
    val versions = mutableListOf("2", "3")
    var recues = 0
    assertThrows(IOException::class.java) {
      carte.completer(voulues, { versions.removeAt(0) }) { _, _, fichier -> recues++ == 0 && ecrire(fichier) }
    }
    assertEquals("1", carte.active()!!.name)
    carte.completer(voulues, { "3" }) { _, _, fichier -> ecrire(fichier) }
    assertEquals(listOf("3"), temporaire.root.list()!!.toList())
    assertEquals(3, tuilesGardees(carte))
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
          {"type":20,"begin_shape_index":0,"time":145,"street_names":["A 75"],"lanes":[{"directions":2},{"directions":34,"valid":32},{"directions":32,"active":32}],"sign":{"exit_number_elements":[{"text":"12"},{"text":"12a"}],"exit_toward_elements":[{"text":"Lyon"},{"text":"Vichy"},{"text":"Riom"}]}},
          {"type":4,"begin_shape_index":1,"time":0,"instruction":"Arrivée."}]}]}}""".replace("\\", "\\\\"),
    )
    val trajet = lireItineraire(reponse)!!
    assertEquals(HORS_RESEAU, trajet.genre)
    assertEquals(listOf(4, 3200, 245), listOf(trajet.trace.size, trajet.distanceM, trajet.dureeS))
    assertEquals(listOf(0, 2, 2, 3), trajet.manoeuvres.map(Manoeuvre::debut))
    assertEquals(listOf("Conduisez vers le nord.", "Étape", "Lyon, Vichy", "Arrivée"), trajet.manoeuvres.map(Manoeuvre::nom))
    assertEquals("12/12a" to listOf(Voie(2, 0), Voie(34, 0), Voie(32, 32)), trajet.manoeuvres[2].run { numero to voies })
    assertNull(lireItineraire(JSONObject("{}")))
  }

  private fun trajet(genre: String) = Trajet(genre, emptyList(), 0, 0, emptyList(), 0, false, 0)

  @Test
  fun auDepartLeTelephoneNAttendPasUnServeurLent() = runBlocking {
    fun <T> lent(valeur: T, ms: Long) = async { delay(ms); valeur }
    val serveur = Essai(listOf(trajet("rapide")))
    suspend fun genre(repond: Deferred<Essai<List<Trajet>>>, telephone: Deferred<Trajet?>, patienceMs: Long) =
      departager(repond, telephone, patienceMs).run { valeur?.single()?.genre ?: raison }
    assertEquals(HORS_RESEAU, genre(lent(serveur, 5_000), lent(trajet(HORS_RESEAU), 0), 50))
    assertEquals("rapide", genre(lent(serveur, 100), lent(trajet(HORS_RESEAU), 5_000), 20))
    assertEquals("rapide", genre(lent(serveur, 100), lent(null, 0), 20))
    assertEquals(HORS_RESEAU, genre(lent(Essai(raison = R.string.sans_reseau), 100), lent(trajet(HORS_RESEAU), 200), 20))
    assertEquals(R.string.service_indisponible, genre(lent(Essai(raison = R.string.service_indisponible), 0), lent(null, 0), 50))
    var calculs = 0
    val telephone = { async(start = CoroutineStart.LAZY) { calculs++; trajet(HORS_RESEAU) } }
    assertEquals("rapide", genre(lent(serveur, 10), telephone(), 5_000))
    assertEquals(R.string.acces_refuse, genre(lent(Essai(raison = R.string.acces_refuse), 0), telephone(), 5_000))
    assertEquals(0, calculs)
    assertEquals(HORS_RESEAU, genre(lent(serveur, 5_000), telephone(), 20))
    assertEquals(1, calculs)
  }
}
