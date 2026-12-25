package fr.plbls.virage

import java.net.URLDecoder

private const val GEO = "geo:"
private const val TEXTE_MAX = 200
private val POINT = Regex("""\s*(-?\d{1,3}(?:\.\d+)?)\s*,\s*(-?\d{1,3}(?:\.\d+)?)\s*(?:[,;][^(]*)?(?:\((.*)\)\s*)?""")

sealed interface Demande {
  data class Point(val lieu: Lieu) : Demande

  data class Texte(val texte: String) : Demande
}

fun demandeDeTrajet(adresse: String) = adresse.startsWith(GEO, ignoreCase = true)

fun lireDemande(adresse: String): Demande? {
  if (!demandeDeTrajet(adresse)) return null
  val corps = adresse.drop(GEO.length).substringBefore('#')
  val texte = decoder(corps.substringAfter('?', "").split('&').firstOrNull { it.startsWith("q=") }.orEmpty().removePrefix("q="))
  val lieu = situer(texte) ?: situer(decoder(corps.substringBefore('?')), texte)
  return lieu?.let(Demande::Point) ?: texte.takeIf(String::isNotEmpty)?.let(Demande::Texte)
}

private fun situer(texte: String, nom: String = ""): Lieu? {
  val (latitude, longitude, etiquette) = POINT.matchEntire(texte)?.destructured ?: return null
  val lieu = Lieu(etiquette.trim().ifEmpty { nom }, "", latitude.toDouble(), longitude.toDouble())
  return lieu.takeIf { (it.latitude != 0.0 || it.longitude != 0.0) && it.latitude in -90.0..90.0 && it.longitude in -180.0..180.0 }
}

private fun decoder(texte: String) = try {
  URLDecoder.decode(texte, "UTF-8").trim().take(TEXTE_MAX)
} catch (_: IllegalArgumentException) {
  ""
}
