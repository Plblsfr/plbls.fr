package fr.plbls.taniere

import java.net.URI

class Adresses(taniere: String, vararg connexion: String) {
  val origine = checkNotNull(origine(taniere)) { "TANIERE_URL invalide" }
  private val connexion = connexion.mapNotNull(::origine)

  fun deTaniere(adresse: String?) = adresse != null && origine(adresse) == origine

  fun dansLAppli(adresse: String) = origine(adresse).let { it == origine || it in connexion }
}

private fun origine(adresse: String): String? {
  val uri = runCatching { URI(adresse) }.getOrNull() ?: return null
  val protocole = uri.scheme?.lowercase()
  val defaut = when (protocole) {
    "https" -> 443
    "http" -> 80
    else -> return null
  }
  val hote = uri.host?.lowercase() ?: return null
  return "$protocole://$hote" + if (uri.port == -1 || uri.port == defaut) "" else ":${uri.port}"
}
