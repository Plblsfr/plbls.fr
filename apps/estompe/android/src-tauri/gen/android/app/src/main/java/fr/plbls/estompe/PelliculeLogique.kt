package fr.plbls.estompe

import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

data class Local(val id: String, val nom: String, val type: String, val taille: Long, val prisLe: Long, val video: Boolean, val dossier: String, val nomDossier: String)

data class Changement(val source: String, val appareil: String, val supprime: Boolean)

object PelliculeLogique {
  const val MORCEAU = 8 shl 20
  const val SEUIL = 50

  private val TYPES = mapOf(
    "jpg" to "image/jpeg", "jpeg" to "image/jpeg", "png" to "image/png", "gif" to "image/gif", "webp" to "image/webp", "heic" to "image/heic",
    "heif" to "image/heif", "avif" to "image/avif", "dng" to "image/x-adobe-dng", "mp4" to "video/mp4", "m4v" to "video/mp4",
    "mov" to "video/quicktime", "3gp" to "video/3gpp", "webm" to "video/webm", "mkv" to "video/x-matroska",
  )

  fun typeDe(nom: String, mime: String?): String? {
    val m = mime.orEmpty().lowercase()
    if ((m.startsWith("image/") || m.startsWith("video/")) && m != "image/svg+xml") return m
    return TYPES[nom.substringAfterLast('.', "").lowercase()]
  }

  fun aEnvoyer(locaux: List<Local>, envoyes: Set<String>): List<Local> = locaux.filter { it.id !in envoyes }.sortedByDescending { it.prisLe }

  fun disparus(envoyes: Set<String>, presents: Set<String>): List<String> = if (presents.isEmpty()) emptyList() else envoyes.filter { it !in presents }.sorted()

  fun aEffacer(courant: Set<String>, changements: List<Changement>, appareil: String, envoyes: Set<String>): Set<String> {
    val r = courant.toMutableSet()
    for (c in changements) {
      if (c.appareil != appareil || c.source !in envoyes) continue
      if (c.supprime) r.add(c.source) else r.remove(c.source)
    }
    return r
  }

  fun dateIso(ms: Long): String? {
    if (ms <= 0) return null
    val f = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.ROOT)
    f.timeZone = TimeZone.getTimeZone("UTC")
    return f.format(Date(ms))
  }

  fun hex(b: ByteArray): String = b.joinToString("") { "%02x".format(it) }

  fun parDefaut(nomDossier: String): Boolean = nomDossier.equals("Camera", ignoreCase = true)
}
