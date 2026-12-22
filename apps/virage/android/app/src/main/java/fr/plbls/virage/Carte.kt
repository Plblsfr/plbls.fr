package fr.plbls.virage

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.Rect
import android.location.Location
import android.view.Gravity
import android.widget.FrameLayout
import android.widget.TextView
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.location.LocationComponentActivationOptions
import org.maplibre.android.location.modes.CameraMode
import org.maplibre.android.location.modes.RenderMode
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style

private const val STYLES = "https://tiles.openfreemap.org/styles/"
private const val ZOOM_SUIVI = 15.0
private val FRANCE = LatLng(46.6, 2.4)

fun adresseStyle(sombre: Boolean) = STYLES + if (sombre) "dark" else "liberty"

class Carte(private val contexte: Context, cycle: Lifecycle, private var sombre: Boolean) : DefaultLifecycleObserver {
  private val carte = MapView(
    contexte,
    MapLibreMapOptions.createFromAttributes(contexte)
      .textureMode(true)
      .attributionEnabled(false)
      .logoEnabled(false)
      .camera(CameraPosition.Builder().target(FRANCE).zoom(5.0).build()),
  )
  private val attribution = TextView(contexte).apply {
    setText(R.string.attribution)
    textSize = 11f
    setPadding(12, 4, 12, 4)
  }
  private var moteur: MapLibreMap? = null
  private var derniere: Location? = null

  val vue = FrameLayout(contexte).apply {
    addView(carte)
    addView(attribution, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.START))
  }

  init {
    carte.onCreate(null)
    carte.getMapAsync {
      moteur = it
      it.uiSettings.isCompassEnabled = false
      appliquerStyle(sombre)
    }
    cycle.addObserver(this)
  }

  fun appliquerStyle(sombre: Boolean) {
    this.sombre = sombre
    attribution.setTextColor(if (sombre) Color.WHITE else Color.BLACK)
    attribution.setBackgroundColor(if (sombre) 0x99000000.toInt() else 0x99FFFFFF.toInt())
    moteur?.setStyle(Style.Builder().fromUri(adresseStyle(sombre))) { style -> activerPosition(style) }
  }

  @SuppressLint("MissingPermission")
  private fun activerPosition(style: Style) {
    val position = moteur?.locationComponent ?: return
    val connue = derniere ?: return
    if (!contexte.positionAutorisee()) return
    val suivi = !position.isLocationComponentActivated || position.cameraMode != CameraMode.NONE
    position.activateLocationComponent(
      LocationComponentActivationOptions.builder(contexte, style).useDefaultLocationEngine(false).build(),
    )
    position.isLocationComponentEnabled = true
    position.renderMode = RenderMode.GPS
    position.forceLocationUpdate(connue)
    if (suivi) recentrer()
  }

  fun placer(position: Location) {
    derniere = position
    val composant = moteur?.locationComponent ?: return
    if (composant.isLocationComponentActivated) composant.forceLocationUpdate(position)
    else moteur?.style?.let(::activerPosition)
  }

  fun recentrer() {
    val composant = moteur?.locationComponent?.takeIf { it.isLocationComponentActivated } ?: return
    composant.setCameraMode(CameraMode.TRACKING_GPS, 0, ZOOM_SUIVI, null, null, null)
  }

  fun zoomer(pas: Double) {
    val moteur = moteur ?: return
    val composant = moteur.locationComponent
    if (composant.isLocationComponentActivated && composant.cameraMode != CameraMode.NONE) {
      composant.zoomWhileTracking(moteur.cameraPosition.zoom + pas)
    } else {
      moteur.animateCamera(CameraUpdateFactory.zoomBy(pas))
    }
  }

  fun glisser(x: Float, y: Float) {
    val moteur = moteur ?: return
    if (moteur.locationComponent.isLocationComponentActivated) moteur.locationComponent.cameraMode = CameraMode.NONE
    moteur.scrollBy(-x, -y)
  }

  fun marges(zone: Rect, largeur: Int, hauteur: Int) {
    vue.post {
      carte.getMapAsync { it.setPadding(zone.left, zone.top, largeur - zone.right, hauteur - zone.bottom) }
      attribution.translationX = zone.left.toFloat()
      attribution.translationY = (zone.bottom - hauteur).toFloat()
    }
  }

  override fun onStart(owner: LifecycleOwner) = carte.onStart()

  override fun onResume(owner: LifecycleOwner) = carte.onResume()

  override fun onPause(owner: LifecycleOwner) = carte.onPause()

  override fun onStop(owner: LifecycleOwner) = carte.onStop()

  override fun onDestroy(owner: LifecycleOwner) {
    moteur = null
    carte.onDestroy()
  }
}
