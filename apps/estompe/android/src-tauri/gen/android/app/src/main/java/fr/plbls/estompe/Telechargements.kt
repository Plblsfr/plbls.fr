package fr.plbls.estompe

import android.Manifest
import android.app.Activity
import android.app.DownloadManager
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.webkit.MimeTypeMap

object Telechargements {
  private val interdits = Regex("[\\\\/:*?\"<>|\\p{Cntrl}]")

  fun nomPropre(nom: String): String = nom.replace(interdits, "_").trim().trim('.').take(150).ifEmpty { "film" }

  fun lancer(activity: Activity, url: String, nom: String): String {
    val uri = Uri.parse(url)
    if (uri.scheme != "https" && uri.scheme != "http") return "Lien de téléchargement invalide."
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q && activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
      activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), 4) }
      return "Autorise l'accès au stockage, puis relance le téléchargement."
    }
    val fichier = nomPropre(nom)
    val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(fichier.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"
    val demande = DownloadManager.Request(uri)
      .setTitle(fichier)
      .setMimeType(mime)
      .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
      .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, fichier)
    return try {
      (activity.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).enqueue(demande)
      ""
    } catch (e: Exception) {
      "Le téléchargement n'a pas pu commencer : ${e.message ?: e.javaClass.simpleName}"
    }
  }
}
