package fr.plbls.estompe

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONException
import org.json.JSONObject

class DownloadService : Service() {
  private var wake: PowerManager.WakeLock? = null
  private var titre = ""
  private var pourcent = 0
  private var restants = 1

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    getSystemService(NotificationManager::class.java)
      .createNotificationChannel(NotificationChannel(CHANNEL, "Téléchargements", NotificationManager.IMPORTANCE_LOW))
    wake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "estompe:telechargements")
      .apply { setReferenceCounted(false); acquire(LIMITE_MS) }
    running = true
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    intent?.getStringExtra("etat")?.let { lire(it) }
    var type = 0
    if (Build.VERSION.SDK_INT >= 29) type = ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
    try {
      ServiceCompat.startForeground(this, NOTIF_ID, notification(), type)
    } catch (e: Exception) {
      DriveService.note("service de téléchargement au premier plan : $e")
      stopSelf()
    }
    return START_NOT_STICKY
  }

  override fun onTimeout(startId: Int, fgsType: Int) {
    DriveService.note("téléchargements : délai d'Android atteint, reprise à la prochaine ouverture")
    stopSelf()
  }

  override fun onDestroy() {
    running = false
    wake?.takeIf { it.isHeld }?.release()
    super.onDestroy()
  }

  private fun lire(json: String) {
    try {
      val o = JSONObject(json)
      titre = o.optString("titre", titre).take(120)
      pourcent = o.optInt("pourcent", pourcent).coerceIn(0, 100)
      restants = o.optInt("restants", restants).coerceAtLeast(1)
    } catch (e: JSONException) {
      DriveService.note("état de téléchargement refusé : $e")
    }
  }

  private fun notification(): Notification {
    val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).putExtra("open", "/#/films/downloads")
      .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    return NotificationCompat.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_notification).setColor(getColor(R.color.notification_accent))
      .setContentTitle(if (restants > 1) "Téléchargement de $restants titres" else "Téléchargement de $titre")
      .setContentText("$pourcent %").setProgress(100, pourcent, false)
      .setOngoing(true).setOnlyAlertOnce(true).setSilent(true).setContentIntent(open)
      .setCategory(NotificationCompat.CATEGORY_PROGRESS).build()
  }

  companion object {
    private const val CHANNEL = "telechargements"
    private const val NOTIF_ID = 4246
    private const val LIMITE_MS = 6L * 60 * 60 * 1000

    @Volatile var running = false

    fun update(c: Context, json: String) {
      try {
        val i = Intent(c, DownloadService::class.java).putExtra("etat", json)
        if (running) c.startService(i) else ContextCompat.startForegroundService(c, i)
      } catch (e: Exception) {
        DriveService.note("démarrage du service de téléchargement : $e")
      }
    }

    fun stop(c: Context) { if (running) c.stopService(Intent(c, DownloadService::class.java)) }
  }
}
