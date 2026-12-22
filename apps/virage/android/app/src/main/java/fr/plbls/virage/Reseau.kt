package fr.plbls.virage

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

class Reponse(val statut: Int, val corps: String)

fun formulaire(vararg champs: Pair<String, String>) =
  champs.joinToString("&") { (nom, valeur) -> "$nom=${URLEncoder.encode(valeur, "UTF-8")}" }

@Throws(IOException::class)
fun requete(adresse: String, corps: String? = null, type: String = "application/json", jeton: String? = null): Reponse {
  val connexion = URL(adresse).openConnection() as HttpURLConnection
  try {
    connexion.connectTimeout = 10_000
    connexion.readTimeout = 70_000
    connexion.instanceFollowRedirects = false
    jeton?.let { connexion.setRequestProperty("Authorization", "Bearer $it") }
    if (corps != null) {
      connexion.requestMethod = "POST"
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
