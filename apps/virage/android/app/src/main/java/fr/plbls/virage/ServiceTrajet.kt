package fr.plbls.virage

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import androidx.lifecycle.LifecycleService
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

private const val CANAL = "trajet"
private const val ARRETER = "fr.plbls.virage.ARRETER"

class ServiceTrajet : LifecycleService() {
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    super.onStartCommand(intent, flags, startId)
    if (intent?.action == ARRETER || !positionAutorisee()) {
      stopSelf()
    } else if (!etat.value) {
      try {
        startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
        etat.value = true
        lifecycleScope.launch { virage.positions.collect {} }
      } catch (_: SecurityException) {
        stopSelf()
      } catch (_: IllegalStateException) {
        stopSelf()
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    etat.value = false
    virage.enRoute.value = null
    super.onDestroy()
  }

  private fun notification(): Notification {
    getSystemService(NotificationManager::class.java)
      .createNotificationChannel(NotificationChannel(CANAL, getString(R.string.trajet), NotificationManager.IMPORTANCE_LOW))
    val ouvrir = PendingIntent.getActivity(this, 0, Intent(this, EcranTelephone::class.java), PendingIntent.FLAG_IMMUTABLE)
    val arreter = PendingIntent.getService(
      this, 0, Intent(this, ServiceTrajet::class.java).setAction(ARRETER), PendingIntent.FLAG_IMMUTABLE,
    )
    return Notification.Builder(this, CANAL)
      .setSmallIcon(R.drawable.ic_trajet)
      .setContentTitle(getString(R.string.trajet))
      .setContentText(getString(R.string.trajet_detail))
      .setCategory(Notification.CATEGORY_NAVIGATION)
      .setOngoing(true)
      .setContentIntent(ouvrir)
      .addAction(
        Notification.Action.Builder(Icon.createWithResource(this, R.drawable.ic_trajet), getString(R.string.arreter), arreter)
          .build(),
      )
      .build()
  }

  companion object {
    private val etat = MutableStateFlow(false)
    val enCours: StateFlow<Boolean> = etat.asStateFlow()

    fun demarrer(contexte: Context) {
      try {
        contexte.startService(Intent(contexte, ServiceTrajet::class.java))
      } catch (_: IllegalStateException) {
      }
    }

    fun arreter(contexte: Context) {
      contexte.stopService(Intent(contexte, ServiceTrajet::class.java))
    }
  }
}
