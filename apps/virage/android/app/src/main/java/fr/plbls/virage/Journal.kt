package fr.plbls.virage

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import android.os.SystemClock
import androidx.annotation.RequiresApi
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.time.Instant
import java.time.OffsetDateTime
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.geojson.utils.PolylineUtils

private const val CONDUITES_MAX = 20
private const val TAILLE_MAX = 5L shl 20
private const val CAUSES_MAX = 5
private const val APPELS_MAX = 15

class Journal(private val dossier: File, private val horloge: () -> Long = SystemClock::elapsedRealtime) {
  private var fichier: File? = null
  private var debut = 0L
  private var entete = emptyArray<Pair<String, Any?>>()

  @Synchronized
  fun ouvrir(vararg champs: Pair<String, Any?>) {
    fichier = creer()
    entete = arrayOf("heure" to OffsetDateTime.now().toString(), *champs)
    noter("debut", *entete)
  }

  @Synchronized
  fun noter(quoi: String, vararg champs: Pair<String, Any?>) {
    fichier?.takeIf { it.length() < TAILLE_MAX }?.let { ecrire(it, quoi, champs) }
  }

  @Synchronized
  fun fermer() {
    noter("fin")
    fichier = null
  }

  @Synchronized
  fun planter(panne: Throwable) {
    val pile = generateSequence(panne) { it.cause }.take(CAUSES_MAX)
      .flatMap { cause -> listOf(cause.javaClass.name) + cause.stackTrace.take(APPELS_MAX).map(StackTraceElement::toString) }
    ecrire(fichier ?: creer(), "plantage", arrayOf("heure" to OffsetDateTime.now().toString(), "pile" to JSONArray(pile.toList())))
  }

  @Synchronized
  @Throws(IOException::class)
  fun copier(vers: OutputStream) = conduites().forEach { conduite -> conduite.inputStream().use { it.copyTo(vers) } }

  @Synchronized
  fun effacer() {
    conduites().forEach(File::delete)
    noter("debut", *entete)
  }

  @Synchronized
  fun vide() = conduites().isEmpty()

  private fun conduites() = dossier.listFiles().orEmpty().sortedBy(File::getName)

  private fun creer(): File {
    dossier.mkdirs()
    conduites().dropLast(CONDUITES_MAX - 1).forEach(File::delete)
    debut = horloge()
    return File(dossier, "${System.currentTimeMillis()}.jsonl")
  }

  private fun ecrire(vers: File, quoi: String, champs: Array<out Pair<String, Any?>>) {
    val ligne = JSONObject().put("t", horloge() - debut).put("quoi", quoi)
    champs.forEach { (nom, valeur) -> ligne.putOpt(nom, valeur) }
    try {
      vers.appendText("$ligne\n")
    } catch (_: IOException) {
      return
    }
  }
}

fun Journal.appeler(chemin: String, appel: () -> Reponse): Reponse {
  val debut = System.nanoTime()
  var statut: Any = "interrompu"
  try {
    return appel().also { statut = it.statut }
  } catch (panne: IOException) {
    statut = panne.javaClass.simpleName
    throw panne
  } finally {
    noter("appel", "service" to chemin.substringBefore('?').substringBefore('/'), "statut" to statut, "ms" to (System.nanoTime() - debut) / 1_000_000)
  }
}

suspend fun <T : Any> Journal.chronometrer(par: String, calculer: suspend () -> T?): T? {
  val debut = System.nanoTime()
  var resultat = "annule"
  try {
    return calculer().also { resultat = if (it == null) "echec" else "trajet" }
  } finally {
    noter("calcul", "par" to par, "resultat" to resultat, "ms" to (System.nanoTime() - debut) / 1_000_000)
  }
}

fun Journal.noterTrace(trajet: Trajet) = noter(
  "trace",
  "geometrie" to PolylineUtils.encode(trajet.trace, 6),
  "manoeuvres" to JSONArray(
    trajet.manoeuvres.map {
      JSONObject().put("type", it.type).put("debut", it.debut).put("duree_s", it.dureeS).put("sortie", it.sortie).put("nom", it.nom)
        .put("texte", it.texte).put("alerte", it.alerte).put("avant", it.avant).put("apres", it.apres).put("rue", it.rue).putOpt("angle", it.angle)
    },
  ),
)

fun Virage.ouvrirLeJournal() = journal.ouvrir(
  "version" to BuildConfig.VERSION_NAME,
  "android" to Build.VERSION.SDK_INT,
  "voiture" to enVoiture,
  "muet" to voix.muette.value,
  "sortie_precedente" to if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) sortiePrecedente() else null,
)

@RequiresApi(Build.VERSION_CODES.R)
private fun Context.sortiePrecedente() = getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(null, 0, 1).firstOrNull()?.let {
  JSONObject().put("motif", it.reason).put("heure", Instant.ofEpochMilli(it.timestamp).toString())
}

suspend fun Virage.journaliser() = coroutineScope {
  launch { gpsPerdu.drop(1).collect { journal.noter("gps", "perdu" to it) } }
  launch { proposition.filterNotNull().collect { journal.noter("detour_propose", "gain_s" to it.gainS, "fermeture" to it.fermeture) } }
  launch {
    bulletin.map { it?.manquantes.orEmpty() }.distinctUntilChanged().drop(1)
      .collect { journal.noter("sources_manquantes", "sources" to JSONArray(it)) }
  }
}
