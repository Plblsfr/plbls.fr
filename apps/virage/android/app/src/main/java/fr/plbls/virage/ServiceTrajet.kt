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
import kotlinx.coroutines.cancel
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
        virage.voix.ouvrir()
        lifecycleScope.launch { virage.guider(virage.voix) { stopSelf() } }
        lifecycleScope.launch { virage.surveiller(virage.voix) }
        lifecycleScope.launch { virage.contourner(virage.voix) }
        lifecycleScope.launch { virage.garderLaCarte() }
        lifecycleScope.launch { virage.garderLesRoutes() }
        lifecycleScope.launch { virage.limiter(virage.voix) }
        lifecycleScope.launch {
          virage.guidage.collect { getSystemService(NotificationManager::class.java).notify(1, notification(it)) }
        }
      } catch (_: SecurityException) {
        stopSelf()
      } catch (_: IllegalStateException) {
        stopSelf()
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    lifecycleScope.cancel()
    getSystemService(NotificationManager::class.java).cancel(1)
    etat.value = false
    virage.enRoute.value = null
    virage.guidage.value = null
    virage.suivie = null
    virage.bulletin.value = null
    virage.vitesse.value = null
    virage.rue.value = ""
    virage.proche.value = null
    virage.proposition.value = null
    virage.voix.fermer()
    super.onDestroy()
  }

  private fun notification(guidage: Guidage? = null): Notification {
    getSystemService(NotificationManager::class.java)
      .createNotificationChannel(NotificationChannel(CANAL, getString(R.string.trajet), NotificationManager.IMPORTANCE_LOW))
    val ouvrir = PendingIntent.getActivity(this, 0, Intent(this, EcranTelephone::class.java), PendingIntent.FLAG_IMMUTABLE)
    val arreter = PendingIntent.getService(
      this, 0, Intent(this, ServiceTrajet::class.java).setAction(ARRETER), PendingIntent.FLAG_IMMUTABLE,
    )
    val veille = virage.enVoiture && guidage == null
    return Notification.Builder(this, CANAL)
      .setSmallIcon(R.drawable.ic_trajet)
      .setContentTitle(guidage?.let { titreConsigne(it) } ?: getString(if (veille) R.string.veille_voiture else R.string.trajet))
      .setContentText(guidage?.let { texteConsigne(it) } ?: getString(if (veille) R.string.veille_voiture_detail else R.string.trajet_detail))
      .setOnlyAlertOnce(true)
      .setCategory(Notification.CATEGORY_NAVIGATION)
      .setOngoing(true)
      .setContentIntent(ouvrir)
      .apply {
        if (!veille) addAction(Notification.Action.Builder(Icon.createWithResource(this@ServiceTrajet, R.drawable.ic_trajet), getString(R.string.arreter), arreter).build())
      }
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
