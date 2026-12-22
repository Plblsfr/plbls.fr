package fr.plbls.virage

import android.Manifest
import android.app.Presentation
import android.graphics.Rect
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.location.Location
import android.view.ViewGroup
import androidx.car.app.AppManager
import androidx.car.app.CarContext
import androidx.car.app.Screen
import androidx.car.app.SurfaceCallback
import androidx.car.app.SurfaceContainer
import androidx.car.app.model.Action
import androidx.car.app.model.ActionStrip
import androidx.car.app.model.CarColor
import androidx.car.app.model.CarIcon
import androidx.car.app.model.MessageTemplate
import androidx.car.app.model.ParkedOnlyOnClickListener
import androidx.car.app.model.Template
import androidx.car.app.navigation.model.MessageInfo
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.core.graphics.drawable.IconCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

class EcranVoiture(contexte: CarContext) : Screen(contexte), SurfaceCallback, DefaultLifecycleObserver {
  private val carte = Carte(contexte, lifecycle, contexte.isDarkMode)
  private var affichage: VirtualDisplay? = null
  private var fenetre: Presentation? = null
  private var largeur = 0
  private var hauteur = 0
  private var suivi: Job? = null
  private var localise = false

  init {
    lifecycle.addObserver(this)
    contexte.getCarService(AppManager::class.java).setSurfaceCallback(this)
  }

  override fun onStart(owner: LifecycleOwner) = suivre()

  private fun suivre() {
    if (suivi != null || !carContext.positionAutorisee()) return
    ServiceTrajet.demarrer(carContext)
    suivi = lifecycleScope.launch {
      launch { carContext.virage.enRoute.collect { carte.tracer(listOfNotNull(it?.trajet)) } }
      carContext.virage.positions.collect(::placer)
    }
  }

  fun placer(position: Location) {
    carte.placer(position)
    if (!localise) {
      localise = true
      invalidate()
    }
  }

  fun changerTheme() = carte.appliquerStyle(carContext.isDarkMode)

  override fun onSurfaceAvailable(conteneur: SurfaceContainer) {
    detacher()
    val surface = conteneur.surface ?: return
    largeur = conteneur.width
    hauteur = conteneur.height
    val ecran = carContext.getSystemService(DisplayManager::class.java).createVirtualDisplay(
      "virage", largeur, hauteur, conteneur.dpi, surface, DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY,
    )
    affichage = ecran
    fenetre = Presentation(carContext, ecran.display).apply {
      setContentView(carte.vue)
      show()
    }
  }

  override fun onSurfaceDestroyed(conteneur: SurfaceContainer) = detacher()

  private fun detacher() {
    fenetre?.dismiss()
    fenetre = null
    (carte.vue.parent as? ViewGroup)?.removeView(carte.vue)
    affichage?.release()
    affichage = null
  }

  override fun onDestroy(owner: LifecycleOwner) = detacher()

  override fun onStableAreaChanged(zone: Rect) {
    if (!zone.isEmpty) carte.marges(zone, largeur, hauteur)
  }

  override fun onScroll(x: Float, y: Float) = carte.glisser(x, y)

  override fun onScale(x: Float, y: Float, facteur: Float) = carte.zoomer(Math.log(facteur.toDouble()) / Math.log(2.0))

  override fun onGetTemplate(): Template {
    if (!carContext.positionAutorisee()) return demanderPosition()
    val modele = NavigationTemplate.Builder()
      .setBackgroundColor(CarColor.PRIMARY)
      .setActionStrip(ActionStrip.Builder().addAction(Action.APP_ICON).build())
      .setMapActionStrip(
        ActionStrip.Builder()
          .addAction(Action.PAN)
          .addAction(action(R.drawable.ic_plus) { carte.zoomer(1.0) })
          .addAction(action(R.drawable.ic_moins) { carte.zoomer(-1.0) })
          .addAction(action(R.drawable.ic_recentrer) { carte.recentrer() })
          .build(),
      )
    if (!localise) {
      modele.setNavigationInfo(
        MessageInfo.Builder(carContext.getString(R.string.position_attendue))
          .setText(carContext.getString(R.string.position_attendue_detail))
          .build(),
      )
    }
    return modele.build()
  }

  private fun demanderPosition(): Template {
    val autoriser = Action.Builder()
      .setTitle(carContext.getString(R.string.autoriser))
      .setOnClickListener(
        ParkedOnlyOnClickListener.create {
          carContext.requestPermissions(
            listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION),
          ) { _, _ ->
            suivre()
            invalidate()
          }
        },
      )
      .build()
    return MessageTemplate.Builder(carContext.getString(R.string.position_refusee))
      .setTitle(carContext.getString(R.string.nom))
      .setHeaderAction(Action.APP_ICON)
      .addAction(autoriser)
      .build()
  }

  private fun action(icone: Int, faire: () -> Unit) = Action.Builder()
    .setIcon(CarIcon.Builder(IconCompat.createWithResource(carContext, icone)).build())
    .setOnClickListener(faire)
    .build()
}
