package fr.plbls.virage

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import androidx.car.app.notification.CarAppExtender
import androidx.car.app.notification.CarPendingIntent
import androidx.core.app.NotificationCompat
import androidx.core.graphics.drawable.toBitmap
import androidx.lifecycle.LifecycleService
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.launch

private const val CANAL = "trajet"
private const val ARRETER = "fr.plbls.virage.ARRETER"
private const val INTERRUPTION = "interruption"
private const val PRES_DU_BUT_M = 300

class ServiceTrajet : LifecycleService() {
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    super.onStartCommand(intent, flags, startId)
    val interrompue = if (intent == null) virage.carnet.reprise.value?.takeIf { it.enCours && it.jusqua > System.currentTimeMillis() }?.route else null
    if (intent?.action == ARRETER) {
      virage.arreterLeTrajet()
    } else if (!positionAutorisee() || intent == null && interrompue == null && !etat.value) {
      stopSelf()
    } else if (!etat.value) {
      try {
        startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
        etat.value = true
        refuse.value = false
        getSystemService(NotificationManager::class.java).cancel(2)
        virage.ouvrirLeJournal()
        virage.voix.ouvrir()
        lifecycleScope.launch { virage.journaliser() }
        lifecycleScope.launch { virage.guider(virage.voix) { stopSelf() } }
        lifecycleScope.launch { virage.surveiller(virage.voix) }
        lifecycleScope.launch { virage.contourner(virage.voix) }
        lifecycleScope.launch { virage.garderLaCarte() }
        lifecycleScope.launch { virage.garderLesRoutes() }
        lifecycleScope.launch { virage.limiter(virage.voix) }
        lifecycleScope.launch { virage.compter() }
        lifecycleScope.launch {
          combine(virage.guidage, virage.gpsPerdu) { guidage, _ -> guidage }.distinctUntilChangedBy { it?.prochaine to contenu(it) }
            .collect { getSystemService(NotificationManager::class.java).notify(1, notification(it)) }
        }
        interrompue?.let { route -> lifecycleScope.launch { if (virage.reprendre(route).valeur == null) interrompre() } }
      } catch (_: SecurityException) {
        if (interrompue == null) refuser() else interrompre()
      } catch (_: IllegalStateException) {
        if (interrompue == null) refuser() else interrompre()
      }
    }
    return START_STICKY
  }

  private fun refuser() {
    refuse.value = true
    stopSelf()
  }

  private fun interrompre() {
    getSystemService(NotificationManager::class.java).run {
      createNotificationChannel(NotificationChannel(INTERRUPTION, getString(R.string.guidage_interrompu), NotificationManager.IMPORTANCE_HIGH))
      notify(
        2,
        NotificationCompat.Builder(this@ServiceTrajet, INTERRUPTION)
          .setSmallIcon(R.drawable.ic_trajet)
          .setContentTitle(getString(R.string.guidage_interrompu))
          .setContentText(getString(R.string.guidage_interrompu_detail))
          .setContentIntent(ouvrir())
          .setAutoCancel(true)
          .build(),
      )
    }
    stopSelf()
  }

  private fun ouvrir() = PendingIntent.getActivity(this, 0, Intent(this, EcranTelephone::class.java), PendingIntent.FLAG_IMMUTABLE)

  override fun onDestroy() {
    lifecycleScope.cancel()
    getSystemService(NotificationManager::class.java).cancel(1)
    etat.value = false
    if (virage.guidage.value?.let { it.arrive || it.resteM < PRES_DU_BUT_M } == true) {
      virage.carnet.finir()
      virage.atteinte.value = virage.enRoute.value?.arrivee
    } else {
      virage.carnet.poser()
    }
    virage.statistiques.finir()
    virage.enRoute.value = null
    virage.circulation.suivre(null, 0)
    virage.guidage.value = null
    virage.suivie = null
    virage.bulletin.value = null
    virage.contraires.value = emptySet()
    virage.vitesse.value = null
    virage.rue.value = ""
    virage.proche.value = null
    virage.proposition.value = null
    virage.voix.fermer()
    virage.journal.fermer()
    super.onDestroy()
  }

  private fun veille(guidage: Guidage?) = virage.enVoiture && guidage == null

  private fun contenu(guidage: Guidage?): Pair<String, String> = when {
    veille(guidage) -> getString(R.string.veille_voiture) to getString(R.string.veille_voiture_detail)
    guidage == null -> getString(R.string.trajet) to getString(R.string.trajet_detail)
    guidage.suit -> "${titreConsigne(guidage)}, ${texteConsigne(guidage)}" to
      if (virage.gpsPerdu.value) getString(R.string.gps_estime) else getString(R.string.arrivee_a, texteHeure(guidage.heure), texteReste(guidage))
    else -> titreConsigne(guidage) to texteConsigne(guidage)
  }

  private fun notification(guidage: Guidage? = null): Notification {
    getSystemService(NotificationManager::class.java)
      .createNotificationChannel(NotificationChannel(CANAL, getString(R.string.trajet), NotificationManager.IMPORTANCE_LOW))
    val arreter = PendingIntent.getService(
      this, 0, Intent(this, ServiceTrajet::class.java).setAction(ARRETER), PendingIntent.FLAG_IMMUTABLE,
    )
    val (titre, texte) = contenu(guidage)
    return NotificationCompat.Builder(this, CANAL)
      .setSmallIcon(R.drawable.ic_trajet)
      .setContentTitle(titre)
      .setContentText(texte)
      .setOnlyAlertOnce(true)
      .setCategory(NotificationCompat.CATEGORY_NAVIGATION)
      .setOngoing(true)
      .setContentIntent(ouvrir())
      .apply {
        if (!veille(guidage)) addAction(R.drawable.ic_trajet, getString(R.string.arreter), arreter)
        if (guidage == null) return@apply
        if (guidage.suit) setLargeIcon(dessin(guidage.prochaine))
        extend(pourLaVoiture(titreConsigne(guidage), texteConsigne(guidage)))
      }
      .build()
  }

  private fun dessin(manoeuvre: Manoeuvre): Bitmap? {
    val cote = resources.getDimensionPixelSize(android.R.dimen.notification_large_icon_width)
    return image(manoeuvre).loadDrawable(this)?.mutate()?.apply { setTint(getColor(R.color.rose_signe)) }?.toBitmap(cote, cote)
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
