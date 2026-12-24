package fr.plbls.estompe

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import androidx.core.content.IntentCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.RandomAccessFile

object Recues {
  private const val MORCEAU = 3 shl 20

  private class Attente(val uris: List<Uri>, val type: String?, val ouvrir: Boolean)
  private var attente: Attente? = null

  fun recevable(schema: String?, autorite: String?, paquet: String): Boolean {
    val a = autorite?.substringAfterLast('@').orEmpty()
    return schema == "content" && a.isNotEmpty() && a != paquet && !a.startsWith("$paquet.")
  }

  fun typeImage(nom: String, type: String?): String? =
    PelliculeLogique.typeDe(nom, type?.takeUnless { '*' in it })?.takeIf { it.startsWith("image/") }

  @Synchronized fun garder(ctx: Context, intent: Intent?): Boolean {
    if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return false
    val uris = when (intent.action) {
      Intent.ACTION_VIEW -> listOf(intent.data)
      Intent.ACTION_SEND -> listOf(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
      Intent.ACTION_SEND_MULTIPLE -> IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
      else -> emptyList<Uri?>()
    }.filterIsInstance<Uri>().filter { recevable(it.scheme, it.authority, ctx.packageName) }
    if (uris.isEmpty()) return false
    attente = Attente(uris, intent.type, intent.action == Intent.ACTION_VIEW)
    return true
  }

  private fun dossier(ctx: Context) = File(ctx.cacheDir, "recues")

  private fun nomDe(ctx: Context, uri: Uri): String? = try {
    ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
  } catch (e: Exception) { null }

  @Synchronized fun prendre(ctx: Context): JSONObject {
    val dossier = dossier(ctx)
    dossier.deleteRecursively()
    val photos = JSONArray()
    val a = attente
    attente = null
    a?.uris?.forEachIndexed { i, uri ->
      try {
        val nom = nomDe(ctx, uri)?.takeIf { it.isNotBlank() } ?: "photo-${i + 1}"
        val type = typeImage(nom, ctx.contentResolver.getType(uri) ?: a.type) ?: return@forEachIndexed
        dossier.mkdirs()
        val copie = File(dossier, "${photos.length()}")
        ctx.contentResolver.openInputStream(uri)?.use { e -> copie.outputStream().use { e.copyTo(it) } } ?: return@forEachIndexed
        photos.put(JSONObject().put("nom", nom).put("type", type).put("taille", copie.length()))
      } catch (e: Exception) {
        File(dossier, "${photos.length()}").delete()
      }
    }
    return JSONObject().put("status", 200).put("photos", photos).put("ouvrir", a?.ouvrir == true).put("refusees", (a?.uris?.size ?: 0) - photos.length())
  }

  @Synchronized fun lire(ctx: Context, numero: Int, position: Long): JSONObject {
    val copie = File(dossier(ctx), "$numero")
    if (position < 0 || !copie.isFile) return JSONObject().put("status", 404)
    val donnees = RandomAccessFile(copie, "r").use { f ->
      ByteArray(minOf(MORCEAU.toLong(), maxOf(0L, f.length() - position)).toInt()).also { f.seek(position); f.readFully(it) }
    }
    if (position + donnees.size >= copie.length()) copie.delete()
    return JSONObject().put("status", 200).put("donnees", Base64.encodeToString(donnees, Base64.NO_WRAP))
  }
}
