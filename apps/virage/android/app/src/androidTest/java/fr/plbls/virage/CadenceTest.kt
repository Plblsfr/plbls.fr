package fr.plbls.virage

import android.Manifest
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Rect
import android.location.Location
import android.location.LocationManager
import android.media.ImageReader
import android.os.Handler
import android.os.SystemClock
import android.util.Log
import androidx.car.app.SurfaceContainer
import androidx.car.app.testing.ScreenController
import androidx.car.app.testing.TestCarContext
import androidx.core.view.children
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.maps.MapView

private const val LARGEUR = 800
private const val HAUTEUR = 480
private const val DENSITE = 160
private const val CHARGEMENT_S = 60
private const val MESURE_S = 10
private const val METRES_PAR_S = 15f

@RunWith(AndroidJUnit4::class)
class CadenceTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private var latitudeVoiture = 48.8606
  private var images = 0

  @Test
  fun laCarteNeSeRedessinePasALArret() {
    instrumentation.uiAutomation.run {
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    }
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    lecteur.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(contexte.mainLooper))
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = false
      val voiture = contexte.createConfigurationContext(Configuration().apply { densityDpi = DENSITE })
      ecran = EcranVoiture(TestCarContext.createCarContext(voiture))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      val carte = EcranVoiture::class.java.getDeclaredField("carte").apply { isAccessible = true }.get(ecran) as Carte
      carte.vue.children.filterIsInstance<MapView>().single()
        .addOnDidFinishRenderingFrameListener(MapView.OnDidFinishRenderingFrameListener { _, _, _ -> images++ })
    }
    compter(ecran, CHARGEMENT_S, METRES_PAR_S)
    val enRoute = compter(ecran, MESURE_S, METRES_PAR_S)
    compter(ecran, MESURE_S, 0f)
    val arret = compter(ecran, MESURE_S, 0f)
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
    Log.i("CadenceTest", "images en route : $enRoute, à l'arrêt : $arret, en $MESURE_S s")
    assertTrue("$enRoute images en $MESURE_S s en route", enRoute >= MESURE_S)
    assertTrue("$arret images en $MESURE_S s à l'arrêt", arret <= 2)
  }

  private fun compter(ecran: EcranVoiture, secondes: Int, vitesse: Float): Int {
    val avant = images
    repeat(secondes) {
      latitudeVoiture += vitesse / 111_320.0
      instrumentation.runOnMainSync { ecran.placer(position(vitesse)) }
      SystemClock.sleep(1000)
    }
    return images - avant
  }

  private fun position(vitesse: Float) = Location(LocationManager.GPS_PROVIDER).apply {
    latitude = latitudeVoiture
    longitude = 2.3376
    accuracy = 5f
    speed = vitesse
    bearing = 0f
    time = System.currentTimeMillis()
    elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
  }
}
