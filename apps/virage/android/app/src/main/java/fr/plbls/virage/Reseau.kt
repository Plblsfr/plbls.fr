package fr.plbls.virage

import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

const val ATTENTE_MS = 70_000

class Reponse(val statut: Int, val corps: String)

fun formulaire(vararg champs: Pair<String, String>) =
  champs.joinToString("&") { (nom, valeur) -> "$nom=${URLEncoder.encode(valeur, "UTF-8")}" }

private fun connecter(adresse: String, jeton: String?, attenteMs: Int) = (URL(adresse).openConnection() as HttpURLConnection).apply {
  connectTimeout = minOf(10_000, attenteMs)
  readTimeout = attenteMs
  instanceFollowRedirects = false
  jeton?.let { setRequestProperty("Authorization", "Bearer $it") }
}

@Throws(IOException::class)
fun recevoir(adresse: String, vers: File, jeton: String): Int {
  val connexion = connecter(adresse, jeton, ATTENTE_MS)
  try {
    val statut = connexion.responseCode
    if (statut == 200) {
      vers.parentFile?.mkdirs()
      val partiel = File(vers.path + ".partiel")
      connexion.inputStream.use { recu -> partiel.outputStream().use(recu::copyTo) }
      if (!partiel.renameTo(vers)) throw IOException("tuile non enregistrée")
    }
    return statut
  } finally {
    connexion.disconnect()
  }
}

@Throws(IOException::class)
fun requete(adresse: String, corps: String? = null, type: String = "application/json", jeton: String? = null, attenteMs: Int = ATTENTE_MS, methode: String = if (corps == null) "GET" else "POST"): Reponse {
  val connexion = connecter(adresse, jeton, attenteMs)
  try {
    connexion.requestMethod = methode
    if (corps != null) {
      connexion.doOutput = true
      connexion.setRequestProperty("Content-Type", type)
      connexion.outputStream.use { it.write(corps.toByteArray()) }
    }
    val statut = connexion.responseCode
    val flux = if (statut in 200..299) connexion.inputStream else connexion.errorStream
    return Reponse(statut, flux?.bufferedReader()?.use { it.readText() }.orEmpty())
  } finally {
    connexion.disconnect()
  }
}
