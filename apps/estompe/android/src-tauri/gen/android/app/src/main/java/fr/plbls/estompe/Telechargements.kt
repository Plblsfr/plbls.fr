package fr.plbls.estompe

import android.Manifest
import android.app.DownloadManager
import android.app.PendingIntent
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.SystemClock
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Base64
import android.webkit.MimeTypeMap
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

object Telechargements {
  private val interdits = Regex("[\\\\/:*?\"<>|\\p{Cntrl}]")
  private const val CANAL = "telechargements"
  private const val INTERVALLE_PAGE = 250L
  private const val INTERVALLE_NOTIFICATION = 1000L

  class Demande(val id: String, val nom: String, val url: String, val donnees: String, val mime: String, val demander: Boolean, val dossier: String)

  private val annulations = ConcurrentHashMap<String, AtomicBoolean>()
  private val gestionnaire = ConcurrentHashMap<String, Long>()
  @Volatile private var enAttente: Demande? = null
  @Volatile private var dossierEnAttente: String? = null

  fun nomPropre(nom: String): String = nom.replace(interdits, "_").trim().trim('.').take(150).ifEmpty { "fichier" }

  fun mimeDe(nom: String, propose: String): String =
    propose.substringBefore(';').trim().ifEmpty { null } ?: MimeTypeMap.getSingleton().getMimeTypeFromExtension(nom.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"

  fun duree(ms: Long): String {
    val s = (ms.coerceAtLeast(0) + 500) / 1000
    if (s < 1) return "moins d’une seconde"
    if (s < 60) return "$s s"
    val m = s / 60
    if (m < 60) return if (s % 60 == 0L) "$m min" else "$m min %02d s".format(s % 60)
    return if (m % 60 == 0L) "${m / 60} h" else "${m / 60} h %02d min".format(m % 60)
  }

  fun taille(octets: Long): String = when {
    octets < 1024 -> "$octets o"
    octets < 1024L * 1024 -> "%.0f Ko".format(octets / 1024.0)
    octets < 1024L * 1024 * 1024 -> "%.1f Mo".format(octets / 1024.0 / 1024)
    else -> "%.2f Go".format(octets / 1024.0 / 1024 / 1024)
  }

  fun avancement(recu: Long, total: Long, ecoule: Long): String {
    val quantite = if (total > 0) "${taille(recu)} sur ${taille(total)}" else taille(recu)
    if (total <= 0 || recu <= 0 || ecoule <= 0) return quantite
    return "$quantite · encore ${duree((total - recu) * ecoule / recu)}"
  }

  private fun lire(json: String): Demande {
    val o = JSONObject(json)
    return Demande(o.getString("id"), nomPropre(o.getString("nom")), o.optString("url"), o.optString("donnees"), o.optString("mime"), o.optBoolean("demander"), o.optString("dossier"))
  }

  fun demarrer(activity: MainActivity, json: String): String {
    val d = try { lire(json) } catch (e: JSONException) { return "Demande de téléchargement invalide." }
    if (d.url.isNotEmpty()) {
      val schema = Uri.parse(d.url).scheme
      if (schema != "https" && schema != "http") return "Lien de téléchargement invalide."
    }
    annulations[d.id] = AtomicBoolean(false)
    if (d.demander) {
      if (enAttente != null) return "Une fenêtre d’enregistrement est déjà ouverte."
      enAttente = d
      activity.runOnUiThread { activity.creerDocument(d.nom, mimeDe(d.nom, d.mime)) }
      return ""
    }
    if (d.dossier.isNotEmpty()) {
      val uri = creerDansDossier(activity, d) ?: return "Le dossier choisi n’est plus accessible : choisis-en un autre dans Paramètres › Application."
      ecrireVers(activity, d, uri)
      return ""
    }
    if (d.url.isEmpty()) return enregistrerDansTelechargements(activity, d)
    return confierAuGestionnaire(activity, d)
  }

  fun annuler(activity: MainActivity, id: String) {
    annulations[id]?.set(true)
    gestionnaire.remove(id)?.let {
      (activity.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).remove(it)
      terminer(activity, id, JSONObject().put("etat", "annule"))
    }
  }

  fun choisirDossier(activity: MainActivity, id: String) {
    dossierEnAttente = id
    activity.runOnUiThread { activity.choisirDossierTelechargement() }
  }

  fun documentCree(activity: MainActivity, uri: Uri?) {
    val d = enAttente ?: return
    enAttente = null
    if (uri == null) terminer(activity, d.id, JSONObject().put("etat", "annule")) else ecrireVers(activity, d, uri)
  }

  fun dossierChoisi(activity: MainActivity, uri: Uri?) {
    val id = dossierEnAttente ?: return
    dossierEnAttente = null
    if (uri == null) return envoyer(activity, JSONObject().put("id", id).put("etat", "annule"))
    try {
      activity.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
      envoyer(activity, JSONObject().put("id", id).put("etat", "dossier").put("dossier", uri.toString()))
    } catch (e: SecurityException) {
      envoyer(activity, JSONObject().put("id", id).put("etat", "erreur").put("message", "Estompe n’a pas obtenu l’accès à ce dossier."))
    }
  }

  private fun envoyer(activity: MainActivity, o: JSONObject) = activity.versPage("window.__estompeTelechargement?.(${JSONObject.quote(o.toString())})")

  private fun progression(activity: MainActivity, id: String, recu: Long, total: Long) =
    envoyer(activity, JSONObject().put("id", id).put("etat", "progression").put("recu", recu).put("total", if (total > 0) total else JSONObject.NULL))

  private fun terminer(activity: MainActivity, id: String, o: JSONObject) {
    annulations.remove(id)
    envoyer(activity, o.put("id", id))
  }

  private fun creerDansDossier(activity: MainActivity, d: Demande): Uri? = try {
    val arbre = Uri.parse(d.dossier)
    val parent = DocumentsContract.buildDocumentUriUsingTree(arbre, DocumentsContract.getTreeDocumentId(arbre))
    DocumentsContract.createDocument(activity.contentResolver, parent, mimeDe(d.nom, d.mime), d.nom)
  } catch (e: Exception) {
    null
  }

  private fun supprimer(activity: MainActivity, uri: Uri) {
    try { DocumentsContract.deleteDocument(activity.contentResolver, uri) } catch (e: Exception) { activity.contentResolver.delete(uri, null, null) }
  }

  private fun ecrireVers(activity: MainActivity, d: Demande, uri: Uri) = thread {
    val annule = annulations[d.id] ?: AtomicBoolean(false)
    val notification = Suivi(activity, d.nom, d.id.hashCode())
    try {
      val sortie = activity.contentResolver.openOutputStream(uri, "wt") ?: throw IllegalStateException("fichier impossible à ouvrir")
      sortie.use { o ->
        if (d.url.isEmpty()) {
          val octets = Base64.decode(d.donnees, Base64.DEFAULT)
          progression(activity, d.id, 0, octets.size.toLong())
          o.write(octets)
          terminer(activity, d.id, JSONObject().put("etat", "termine").put("recu", octets.size))
          return@thread
        }
        val connexion = URL(d.url).openConnection() as HttpURLConnection
        try {
          if (connexion.responseCode !in 200..299) throw IllegalStateException("le serveur répond ${connexion.responseCode}")
          val total = connexion.contentLengthLong
          val recu = copier(connexion.inputStream, o, annule) { n -> progression(activity, d.id, n, total); notification.avancer(n, total) }
          if (annule.get()) throw InterruptedException()
          notification.fin(uri, mimeDe(d.nom, d.mime))
          terminer(activity, d.id, JSONObject().put("etat", "termine").put("recu", recu))
        } finally {
          connexion.disconnect()
        }
      }
    } catch (e: InterruptedException) {
      notification.retirer()
      supprimer(activity, uri)
      terminer(activity, d.id, JSONObject().put("etat", "annule"))
    } catch (e: Exception) {
      notification.retirer()
      supprimer(activity, uri)
      terminer(activity, d.id, JSONObject().put("etat", "erreur").put("message", "${d.nom} n’a pas pu être enregistré : ${e.message ?: e.javaClass.simpleName}"))
    }
  }

  private fun copier(entree: InputStream, sortie: OutputStream, annule: AtomicBoolean, avancer: (Long) -> Unit): Long {
    val tampon = ByteArray(64 * 1024)
    var recu = 0L
    var dernier = 0L
    avancer(0)
    entree.use { i ->
      while (!annule.get()) {
        val n = i.read(tampon)
        if (n < 0) break
        sortie.write(tampon, 0, n)
        recu += n
        val maintenant = SystemClock.elapsedRealtime()
        if (maintenant - dernier >= INTERVALLE_PAGE) {
          avancer(recu)
          dernier = maintenant
        }
      }
    }
    avancer(recu)
    return recu
  }

  private fun enregistrerDansTelechargements(activity: MainActivity, d: Demande): String {
    val mime = mimeDe(d.nom, d.mime)
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && !permissionStockage(activity)) return "Autorise l’accès au stockage, puis relance le téléchargement."
    thread {
      try {
        val octets = Base64.decode(d.donnees, Base64.DEFAULT)
        progression(activity, d.id, 0, octets.size.toLong())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
          val valeurs = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, d.nom)
            put(MediaStore.MediaColumns.MIME_TYPE, mime)
            put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
          }
          val uri = activity.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, valeurs) ?: throw IllegalStateException("dossier Téléchargements inaccessible")
          activity.contentResolver.openOutputStream(uri, "wt")?.use { it.write(octets) } ?: throw IllegalStateException("fichier impossible à ouvrir")
        } else {
          @Suppress("DEPRECATION")
          val dossier = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).apply { mkdirs() }
          fichierLibre(dossier, d.nom).writeBytes(octets)
        }
        terminer(activity, d.id, JSONObject().put("etat", "termine").put("recu", octets.size))
      } catch (e: Exception) {
        terminer(activity, d.id, JSONObject().put("etat", "erreur").put("message", "${d.nom} n’a pas pu être enregistré : ${e.message ?: e.javaClass.simpleName}"))
      }
    }
    return ""
  }

  fun fichierLibre(dossier: File, nom: String): File {
    val f = File(dossier, nom)
    if (!f.exists()) return f
    val point = nom.lastIndexOf('.')
    val (racine, extension) = if (point > 0) nom.substring(0, point) to nom.substring(point) else nom to ""
    return (1..9999).asSequence().map { File(dossier, "$racine ($it)$extension") }.firstOrNull { !it.exists() } ?: f
  }

  private fun permissionStockage(activity: MainActivity): Boolean {
    if (activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED) return true
    activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), 4) }
    return false
  }

  private fun confierAuGestionnaire(activity: MainActivity, d: Demande): String {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && !permissionStockage(activity)) return "Autorise l’accès au stockage, puis relance le téléchargement."
    val demande = DownloadManager.Request(Uri.parse(d.url))
      .setTitle(d.nom)
      .setMimeType(mimeDe(d.nom, d.mime))
      .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE)
      .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, d.nom)
    val dm = activity.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
    val numero = try { dm.enqueue(demande) } catch (e: Exception) { return "Le téléchargement n’a pas pu commencer : ${e.message ?: e.javaClass.simpleName}" }
    gestionnaire[d.id] = numero
    thread { suivre(activity, dm, d, numero) }
    return ""
  }

  private fun suivre(activity: MainActivity, dm: DownloadManager, d: Demande, numero: Long) {
    val debut = SystemClock.elapsedRealtime()
    while (gestionnaire[d.id] == numero) {
      val etat = dm.query(DownloadManager.Query().setFilterById(numero))?.use { c ->
        if (!c.moveToFirst()) null
        else Triple(c.getInt(c.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS)), c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR)), c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES)))
      }
      if (etat == null) {
        gestionnaire.remove(d.id)
        terminer(activity, d.id, JSONObject().put("etat", "annule"))
        return
      }
      val (statut, recu, total) = etat
      when (statut) {
        DownloadManager.STATUS_SUCCESSFUL -> {
          gestionnaire.remove(d.id)
          Suivi(activity, d.nom, d.id.hashCode()).fin(dm.getUriForDownloadedFile(numero), mimeDe(d.nom, d.mime), SystemClock.elapsedRealtime() - debut)
          terminer(activity, d.id, JSONObject().put("etat", "termine").put("recu", recu))
          return
        }
        DownloadManager.STATUS_FAILED -> {
          gestionnaire.remove(d.id)
          terminer(activity, d.id, JSONObject().put("etat", "erreur").put("message", "Le téléchargement de ${d.nom} a échoué."))
          return
        }
        DownloadManager.STATUS_RUNNING -> progression(activity, d.id, recu, total)
      }
      SystemClock.sleep(500)
    }
  }

  class Suivi(private val context: Context, private val nom: String, private val numero: Int) {
    private val debut = SystemClock.elapsedRealtime()
    private var dernier = 0L

    private fun base() = NotificationCompat.Builder(context, CANAL).setSmallIcon(R.drawable.ic_notification).setColor(context.getColor(R.color.notification_accent)).setContentTitle(nom).setOnlyAlertOnce(true)

    private fun montrer(n: NotificationCompat.Builder) {
      try { NotificationManagerCompat.from(context).notify("telechargement", numero, n.build()) } catch (e: SecurityException) { }
    }

    fun avancer(recu: Long, total: Long) {
      val maintenant = SystemClock.elapsedRealtime()
      if (maintenant - dernier < INTERVALLE_NOTIFICATION) return
      dernier = maintenant
      val part = if (total > 0) (recu * 100 / total).toInt() else 0
      montrer(base().setContentText(avancement(recu, total, maintenant - debut)).setOngoing(true).setProgress(100, part, total <= 0))
    }

    fun fin(uri: Uri?, mime: String, ecoule: Long = SystemClock.elapsedRealtime() - debut) {
      val n = base().setContentText("Téléchargé en ${duree(ecoule)}").setAutoCancel(true)
      if (uri != null) {
        val ouvrir = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        n.setContentIntent(PendingIntent.getActivity(context, numero, ouvrir, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
      }
      montrer(n)
    }

    fun retirer() = NotificationManagerCompat.from(context).cancel("telechargement", numero)
  }
}
