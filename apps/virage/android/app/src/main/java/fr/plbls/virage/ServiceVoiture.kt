package fr.plbls.virage

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import androidx.car.app.CarAppService
import androidx.car.app.Screen
import androidx.car.app.Session
import androidx.car.app.validation.HostValidator
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner

class ServiceVoiture : CarAppService() {
  override fun createHostValidator(): HostValidator =
    if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
      HostValidator.ALLOW_ALL_HOSTS_VALIDATOR
    } else {
      HostValidator.Builder(this).addAllowedHosts(androidx.car.app.R.array.hosts_allowlist_sample).build()
    }

  override fun onCreateSession(): Session = SessionVoiture()
}

class SessionVoiture : Session(), DefaultLifecycleObserver {
  private var ecran: EcranVoiture? = null

  init {
    lifecycle.addObserver(this)
  }

  override fun onCreateScreen(intent: Intent): Screen = EcranVoiture(carContext).also { ecran = it }

  override fun onCarConfigurationChanged(configuration: Configuration) {
    ecran?.changerTheme()
  }

  override fun onDestroy(owner: LifecycleOwner) = ServiceTrajet.arreter(carContext)
}
