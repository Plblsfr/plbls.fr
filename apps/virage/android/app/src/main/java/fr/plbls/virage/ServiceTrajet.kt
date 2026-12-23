package fr.plbls.virage

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import androidx.car.app.notification.CarAppExtender
import androidx.car.app.notification.CarPendingIntent
import androidx.core.app.NotificationCompat
import androidx.lifecycle.LifecycleService
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

private const val CANAL = "trajet"
private const val ARRETER = "fr.plbls.virage.ARRETER"
private const val PRES_DU_BUT_M = 300

class ServiceTrajet : LifecycleService() {
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    super.onStartCommand(intent, flags, startId)
    if (intent?.action == ARRETER) {
      virage.arreterLeTrajet()
    } else if (!positionAutorisee()) {
      stopSelf()
    } else if (!etat.value) {
      try {
        startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
        etat.value = true
        refuse.value = false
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
        refuser()
      } catch (_: IllegalStateException) {
        refuser()
      }
    }
    return START_NOT_STICKY
  }

  private fun refuser() {
    refuse.value = true
    stopSelf()
  }

  override fun onDestroy() {
    lifecycleScope.cancel()
    getSystemService(NotificationManager::class.java).cancel(1)
    etat.value = false
    if (virage.guidage.value?.let { it.arrive || it.resteM < PRES_DU_BUT_M } == true) virage.carnet.finir()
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
    val titre = guidage?.let { titreConsigne(it) } ?: getString(if (veille) R.string.veille_voiture else R.string.trajet)
    val texte = guidage?.let { texteConsigne(it) } ?: getString(if (veille) R.string.veille_voiture_detail else R.string.trajet_detail)
    return NotificationCompat.Builder(this, CANAL)
      .setSmallIcon(R.drawable.ic_trajet)
      .setContentTitle(titre)
      .setContentText(texte)
      .setOnlyAlertOnce(true)
      .setCategory(NotificationCompat.CATEGORY_NAVIGATION)
      .setOngoing(true)
      .setContentIntent(ouvrir)
      .apply {
        if (!veille) addAction(R.drawable.ic_trajet, getString(R.string.arreter), arreter)
        if (guidage != null) extend(pourLaVoiture(titre, texte))
      }
      .build()
  }

  private fun pourLaVoiture(titre: String, texte: String): CarAppExtender {
    val ouvrir = Intent(Intent.ACTION_VIEW).setComponent(ComponentName(this, ServiceVoiture::class.java))
    return CarAppExtender.Builder()
      .setContentTitle(titre)
      .setContentText(texte)
      .setContentIntent(CarPendingIntent.getCarApp(this, 0, ouvrir, PendingIntent.FLAG_UPDATE_CURRENT))
      .build()
  }

  companion object {
    private val etat = MutableStateFlow(false)
    val enCours: StateFlow<Boolean> = etat.asStateFlow()
    private val refuse = MutableStateFlow(false)
    val refus: StateFlow<Boolean> = refuse.asStateFlow()

    fun demarrer(contexte: Context) {
      try {
        contexte.startService(Intent(contexte, ServiceTrajet::class.java))
      } catch (_: IllegalStateException) {
        refuse.value = true
      }
    }

    fun arreter(contexte: Context) {
      contexte.stopService(Intent(contexte, ServiceTrajet::class.java))
    }
  }
}
