package fr.plbls.virage

import android.Manifest
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.location.Location
import android.location.LocationManager
import android.media.ImageReader
import android.os.SystemClock
import androidx.car.app.SurfaceContainer
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.car.app.testing.ScreenController
import androidx.car.app.testing.TestCarContext
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val LARGEUR = 800
private const val HAUTEUR = 480

@RunWith(AndroidJUnit4::class)
class RenduVoitureTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext

  @Test
  fun laCarteSAfficheSurLaSurfaceDeLaVoiture() {
    instrumentation.uiAutomation.run {
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    }
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    instrumentation.runOnMainSync {
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, 160))
      assertTrue(ecran.onGetTemplate() is NavigationTemplate)
    }
    val vide = attendre(lecteur, 60_000) { it >= 2 }
    assertTrue("Surface restée vide : $vide couleurs", vide >= 2)
    instrumentation.runOnMainSync { ecran.placer(paris()) }
    val couleurs = attendre(lecteur, 240_000) { it >= 60 }
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
    assertTrue("Carte absente : $couleurs couleurs", couleurs >= 60)
  }

  private fun paris() = Location(LocationManager.GPS_PROVIDER).apply {
    latitude = 48.8606
    longitude = 2.3376
    accuracy = 5f
    bearing = 45f
    time = System.currentTimeMillis()
    elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
  }

  private fun attendre(lecteur: ImageReader, delai: Long, suffit: (Int) -> Boolean): Int {
    val fin = SystemClock.uptimeMillis() + delai
    var couleurs = 0
    while (SystemClock.uptimeMillis() < fin && !suffit(couleurs)) {
      SystemClock.sleep(1000)
      lecteur.acquireLatestImage()?.use { image ->
        val plan = image.planes[0]
        val rendu = Bitmap.createBitmap(plan.rowStride / plan.pixelStride, HAUTEUR, Bitmap.Config.ARGB_8888)
        rendu.copyPixelsFromBuffer(plan.buffer)
        val points = IntArray(rendu.width * HAUTEUR).also { rendu.getPixels(it, 0, rendu.width, 0, 0, rendu.width, HAUTEUR) }
        couleurs = points.toHashSet().size
        File(contexte.getExternalFilesDir(null), "voiture.png").outputStream().use { rendu.compress(Bitmap.CompressFormat.PNG, 100, it) }
      }
    }
    return couleurs
  }
}
