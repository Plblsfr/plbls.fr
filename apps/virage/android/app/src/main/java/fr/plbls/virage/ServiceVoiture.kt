package fr.plbls.virage

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import androidx.car.app.CarAppService
import androidx.car.app.CarToast
import androidx.car.app.Screen
import androidx.car.app.ScreenManager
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

  override fun onCreateScreen(intent: Intent): Screen {
    val racine = EcranVoiture(carContext, lifecycle).also { ecran = it }
    val demande = recevoir(intent) ?: return racine
    carContext.getCarService(ScreenManager::class.java).push(racine)
    return ouvrir(demande)
  }

  override fun onNewIntent(intent: Intent) {
    val demande = recevoir(intent) ?: return
    carContext.getCarService(ScreenManager::class.java).run {
      popToRoot()
      push(ouvrir(demande))
    }
  }

  private fun recevoir(intent: Intent): Demande? {
    val adresse = intent.dataString?.takeIf(::demandeDeTrajet) ?: return null
    if (!carContext.virage.accessible() || !carContext.positionAutorisee()) return null
    return lireDemande(adresse).also { if (it == null) CarToast.makeText(carContext, R.string.lieu_illisible, CarToast.LENGTH_LONG).show() }
  }

  private fun ouvrir(demande: Demande): Screen = when (demande) {
    is Demande.Point -> EcranTrajets(carContext, demande.lieu)
    is Demande.Texte -> EcranDestinations(carContext, demande = demande.texte)
  }

  override fun onCarConfigurationChanged(configuration: Configuration) {
    ecran?.changerTheme()
  }

  override fun onDestroy(owner: LifecycleOwner) = ServiceTrajet.arreter(carContext)
}
