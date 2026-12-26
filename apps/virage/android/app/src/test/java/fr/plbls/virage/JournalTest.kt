package fr.plbls.virage

import java.io.ByteArrayOutputStream
import java.io.File
import java.net.SocketTimeoutException
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.maplibre.geojson.Point
import org.maplibre.geojson.utils.PolylineUtils

class JournalTest {
  @get:Rule
  val dossier = TemporaryFolder()
  private var maintenant = 0L
  private val journal by lazy { Journal(File(dossier.root, "journal")) { maintenant } }

  private fun texte() = ByteArrayOutputStream().also(journal::copier).toString("UTF-8")

  private fun lignes(texte: String = texte()) = texte.lines().filter(String::isNotBlank).map(::JSONObject)

  @Test
  fun nEcritQuePendantUneConduite() {
    journal.noter("gps", "perdu" to true)
    assertTrue(journal.vide())
    journal.ouvrir("voiture" to true)
    maintenant = 1500
    journal.noter("gps", "perdu" to true, "echec" to null)
    journal.fermer()
    journal.noter("gps", "perdu" to false)
    assertEquals(listOf("debut", "gps", "fin"), lignes().map { it.getString("quoi") })
    assertEquals(1500, lignes()[1].getInt("t"))
    journal.effacer()
    assertTrue(journal.vide())
  }

  @Test
  fun effacerEnConduiteGardeLeDebut() {
    journal.ouvrir("voiture" to true)
    journal.noter("gps", "perdu" to true)
    journal.effacer()
    journal.noter("arrivee")
    journal.fermer()
    assertEquals(listOf("debut", "arrivee", "fin"), lignes().map { it.getString("quoi") })
    assertTrue(lignes().first().getBoolean("voiture"))
  }

  @Test
  fun resteBorne() {
    repeat(25) {
      journal.ouvrir()
      Thread.sleep(2)
    }
    assertEquals(20, lignes().size)
    repeat(3) { journal.noter("essai", "long" to "x".repeat(4_000_000)) }
    assertEquals(2, lignes().count { it.getString("quoi") == "essai" })
  }

  @Test
  fun neGardeNiPositionNiAdresse() {
    journal.ouvrir()
    listOf("alertes?bbox=-4.48,48.40,-4.47,48.41", "carte-routiere/12/2/000764553", "recherche?q=rue+de+Brest").forEach { chemin ->
      journal.appeler(chemin) { Reponse(200, "48.407814") }
    }
    assertThrows(SocketTimeoutException::class.java) { journal.appeler("meteo?lat=48.4&lon=-4.5") { throw SocketTimeoutException("48.4") } }
    journal.planter(IllegalStateException("48.407814", RuntimeException("rue de Brest")))
    assertFalse(Regex("48[.]4|4[.]4|764553|Brest").containsMatchIn(texte().replace(Regex("\"heure\":\"[^\"]*\""), "")))
    assertEquals(listOf("alertes", "carte-routiere", "recherche", "meteo"), lignes().mapNotNull { it.optString("service").ifEmpty { null } })
    assertEquals("SocketTimeoutException", lignes()[4].getString("statut"))
    assertEquals("java.lang.IllegalStateException", lignes().last().getJSONArray("pile").getString(0))
  }

  @Test
  fun unPlantageHorsConduiteEstGarde() {
    journal.planter(IllegalStateException())
    assertEquals("plantage", lignes().single().getString("quoi"))
  }

  @Test
  fun laVoixSeRejoue() {
    journal.ouvrir()
    val file = FileVocale { geste, message -> journal.noter("voix", "geste" to geste, "n" to message.numero, "parole" to message.parole.name) }
    fun a(moment: Long, faire: FileVocale.(Long) -> Unit) {
      maintenant = moment
      file.faire(moment)
    }
    a(0) { ajouter(Parole.ALERTE, it) { "zone" } }
    a(0) { suivant(it) }
    a(500) { ajouter(Parole.ANNONCE, it) { null } }
    a(600) { ajouter(Parole.ALERTE, it) { "accident" } }
    a(1000) { ajouter(Parole.CONSIGNE, it) { "tournez" } }
    a(1000) { suivant(it) }
    a(1100) { reporter() }
    a(9000) { suivant(it) }
    a(12_000) { finir() }
    a(12_000) { suivant(it) }
    val (dites, rejouees) = rejouer(lignes())
    assertEquals(listOf(1, 4, 4), dites)
    assertEquals(dites, rejouees)
    val faussees = lignes().onEach { if (it.optString("geste") == "ajoutee" && it.getInt("n") == 4) it.put("parole", "ALERTE") }
    assertFalse(rejouer(faussees).run { first == second })
  }

  @Test
  fun leTrajetSeRejoue() {
    fun manoeuvre(type: Int, debut: Int, nom: String) = Manoeuvre(type, debut, 60.0, 0, nom, "Tournez.", "Tournez à $nom.", "Tournez.", "Continuez.")
    val trace = listOf(Point.fromLngLat(-4.48, 48.40), Point.fromLngLat(-4.48, 48.41), Point.fromLngLat(-4.46, 48.41))
    val trajet = Trajet("rapide", trace, 2600, 180, emptyList(), 0, false, 0, listOf(manoeuvre(1, 0, "Nord"), manoeuvre(10, 1, "Est"), manoeuvre(4, 2, "But")))
    journal.ouvrir()
    journal.noter("trajet")
    journal.noterTrace(trajet)
    val guide = Guide(trajet)
    repeat(100) { i ->
      val estimee = i in 20..24
      val (lat, lon) = if (i < 70) 48.40 + i * 0.000135 to -4.48 else 48.4094 to -4.48 - (i - 70) * 0.0002
      val (etape, consigne) = if (estimee) guide.estimer(15.0, i * 1000L) else guide.avancer(lat, lon, 5.0, 15.0, i * 1000L, 0)
      journal.noter(
        "position", "lat" to lat, "lon" to lon, "precision_m" to 5.0, "vitesse" to 15.0, "cap" to 0, "estimee" to estimee, "maintenant" to i * 1000L,
        "parcouru" to guide.parcouru.toInt(), "hors_route" to etape.horsRoute, "consigne" to consigne?.texte,
      )
    }
    val (notees, rejouees) = rejouerLeGuidage(lignes())
    assertEquals(100, notees.size)
    assertTrue(notees.any { it.contains("Dans") } && notees.last().contains("true"))
    assertEquals(notees, rejouees)
    assertFalse(rejouerLeGuidage(lignes().onEach { if (it.has("lat")) it.put("lat", 48.40) }).run { first == second })
  }

  @Test
  fun unVraiJournalSeRejoue() {
    val recu = System.getenv("VIRAGE_JOURNAL") ?: return
    val conduites = mutableListOf<MutableList<JSONObject>>()
    lignes(File(recu).readText()).forEach {
      if (it.getString("quoi") == "debut" || conduites.isEmpty()) conduites += mutableListOf<JSONObject>()
      conduites.last() += it
    }
    conduites.forEach { conduite -> rejouer(conduite).let { (dites, rejouees) -> assertEquals(conduite.first().toString(), dites, rejouees) } }
    conduites.forEach { conduite -> rejouerLeGuidage(conduite).let { (notees, rejouees) -> assertEquals(notees.joinToString("\n"), rejouees.joinToString("\n")) } }
  }

  private fun rejouerLeGuidage(conduite: List<JSONObject>): Pair<List<String>, List<String>> {
    var guide: Guide? = null
    val notees = mutableListOf<String>()
    val rejouees = mutableListOf<String>()
    conduite.forEach {
      when (it.getString("quoi")) {
        "trajet" -> guide = null
        "trace" -> guide = Guide(relireTrajet(it))
        "position" -> guide?.run {
          val vitesse = it.getDouble("vitesse")
          val maintenant = it.getLong("maintenant")
          val (etape, consigne) = if (it.getBoolean("estimee")) estimer(vitesse, maintenant) else avancer(
            it.getDouble("lat"), it.getDouble("lon"), it.getDouble("precision_m"), vitesse, maintenant, if (it.has("cap")) it.getInt("cap") else null,
          )
          notees += "${it.getLong("t")} ${it.getInt("parcouru")} ${it.getBoolean("hors_route")} ${it.optString("consigne")}"
          rejouees += "${it.getLong("t")} ${parcouru.toInt()} ${etape.horsRoute} ${consigne?.texte.orEmpty()}"
        }
      }
    }
    return notees to rejouees
  }

  private fun relireTrajet(trace: JSONObject) = Trajet(
    "rejoue", PolylineUtils.decode(trace.getString("geometrie"), 6), 0, 0, emptyList(), 0, false, 0,
    trace.getJSONArray("manoeuvres").objets().map {
      Manoeuvre(
        it.getInt("type"), it.getInt("debut"), it.getDouble("duree_s"), it.getInt("sortie"), it.getString("nom"), it.getString("texte"),
        it.getString("alerte"), it.getString("avant"), it.getString("apres"), it.getString("rue"), if (it.has("angle")) it.getInt("angle") else null,
      )
    },
  )

  private fun rejouer(conduite: List<JSONObject>): Pair<List<Int>, List<Int?>> {
    val gestes = conduite.filter { it.getString("quoi") == "voix" }
    val inutiles = gestes.filter { it.getString("geste") == "inutile" }.map { it.getInt("n") }
    val file = FileVocale()
    val dites = mutableListOf<Int>()
    val rejouees = mutableListOf<Int?>()
    gestes.forEach { geste ->
      val moment = geste.getLong("t")
      val n = geste.getInt("n")
      when (geste.getString("geste")) {
        "ajoutee" -> file.ajouter(Parole.valueOf(geste.getString("parole")), moment) { "$n".takeUnless { n in inutiles } }
        "finie" -> file.finir()
        "reportee" -> file.reporter()
        "dite" -> {
          dites += n
          rejouees += file.suivant(moment)?.toInt()
        }
      }
    }
    return dites to rejouees
  }
}
