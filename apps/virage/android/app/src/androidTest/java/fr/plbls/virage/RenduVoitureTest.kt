package fr.plbls.virage

import android.Manifest
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.graphics.Rect
import android.location.Location
import android.location.LocationManager
import android.media.ImageReader
import android.os.SystemClock
import androidx.car.app.HandshakeInfo
import androidx.car.app.SurfaceContainer
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.Row
import androidx.car.app.model.SearchTemplate
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.car.app.navigation.model.RoutingInfo
import androidx.car.app.testing.ScreenController
import androidx.car.app.testing.TestCarContext
import androidx.car.app.versioning.CarAppApiLevels
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.geojson.Point

private const val LARGEUR = 800
private const val HAUTEUR = 480
private const val DENSITE = 160
private const val DESSIN_ATTENDU = 25
private const val STABILISATION_MS = 20_000L

@RunWith(AndroidJUnit4::class)
class RenduVoitureTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val ecranDeVoiture = Configuration().apply { densityDpi = DENSITE }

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
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte.createConfigurationContext(ecranDeVoiture)))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      assertTrue(ecran.onGetTemplate() is NavigationTemplate)
    }
    instrumentation.runOnMainSync {
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      ecran.placer(paris())
    }
    attendre(lecteur, 240_000)
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de Rivoli", "", "", "", "")
    contexte.virage.guidage.value = Guidage(virer, null, 250, 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = false)
    contexte.virage.vitesse.value = Vitesse(70, Motif.TEMPORAIRE, exces = true)
    instrumentation.runOnMainSync { ecran.placer(paris().apply { speed = 17f }) }
    SystemClock.sleep(STABILISATION_MS)
    val dessin = attendre(lecteur, 10_000)
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
    contexte.virage.guidage.value = null
    assertTrue("Carte absente : $dessin % de la surface dessinée", dessin >= DESSIN_ATTENDU)
  }

  @Test
  fun leGuidageSAfficheDansLaVoiture() {
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de Rivoli", "", "", "", "")
    val finir = virer.copy(type = 4, nom = "Arrivée")
    val etape = Guidage(virer, finir, 250, 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = false)
    instrumentation.runOnMainSync {
      val voiture = TestCarContext.createCarContext(contexte)
      voiture.updateHandshakeInfo(HandshakeInfo(contexte.packageName, CarAppApiLevels.LEVEL_5))
      val ecran = EcranVoiture(voiture)
      val controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.placer(paris())
      fun consigne() = (ecran.onGetTemplate() as NavigationTemplate).navigationInfo
      assertNull(consigne())
      contexte.virage.guidage.value = etape
      ecran.annoncer(etape)
      val modele = ecran.onGetTemplate() as NavigationTemplate
      val route = modele.navigationInfo as RoutingInfo
      assertEquals("Rue de Rivoli", route.currentStep?.cue.toString())
      assertEquals(250.0, route.currentDistance!!.displayDistance, 0.0)
      assertEquals("Arrivée", route.nextStep?.cue.toString())
      assertEquals(480L, modele.destinationTravelEstimate?.remainingTimeSeconds)
      ecran.alerter(Proche(Alerte("z", ZONE, "Zone de danger", listOf(Point.fromLngLat(2.34, 48.86))), 800, 300))
      ecran.proposer(Proposition(EnRoute(Lieu("Lyon", "", 45.76, 4.84)), 480, false))
      ecran.confirmer(Lieu("12 Rue Gay-Lussac", "75005, Paris", 48.8456, 2.3413))
      val destinations = EcranDestinations(voiture).onGetTemplate() as SearchTemplate
      assertEquals(listOf("Maison", "Travail"), destinations.itemList!!.items.take(2).map { (it as Row).title.toString() })
      val stations = EcranStations(voiture).onGetTemplate() as ListTemplate
      assertEquals(contexte.getString(R.string.trajet_fini), stations.singleList!!.noItemsMessage.toString())
      contexte.virage.guidage.value = etape.copy(horsRoute = true)
      assertTrue((consigne() as RoutingInfo).isLoading)
      contexte.virage.guidage.value = null
      ecran.annoncer(null)
      controle.moveToState(Lifecycle.State.DESTROYED)
    }
  }

  @Test
  fun laRechercheDonneDesLieuxDansLaVoiture() {
    lateinit var ecran: EcranDestinations
    lateinit var controle: ScreenController
    instrumentation.runOnMainSync {
      val voiture = TestCarContext.createCarContext(contexte)
      voiture.updateHandshakeInfo(HandshakeInfo(contexte.packageName, CarAppApiLevels.LEVEL_5))
      ecran = EcranDestinations(voiture)
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSearchSubmitted("Vitré")
    }
    fun titres(): List<String> {
      var titres = emptyList<String>()
      instrumentation.runOnMainSync {
        titres = (ecran.onGetTemplate() as SearchTemplate).itemList!!.items.map { (it as Row).title.toString() }
      }
      return titres
    }
    val fin = SystemClock.uptimeMillis() + 60_000
    while (SystemClock.uptimeMillis() < fin && "Vitré" !in titres()) SystemClock.sleep(500)
    assertTrue("Vitré absent : ${titres()}", "Vitré" in titres())
    instrumentation.runOnMainSync { ecran.onSearchTextChanged("") }
    assertEquals(listOf("Maison", "Travail"), titres().take(2))
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
  }

  private fun paris() = Location(LocationManager.GPS_PROVIDER).apply {
    latitude = 48.8606
    longitude = 2.3376
    accuracy = 5f
    bearing = 45f
    time = System.currentTimeMillis()
    elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
  }

  private fun attendre(lecteur: ImageReader, delai: Long): Int {
    val fin = SystemClock.uptimeMillis() + delai
    var dessin = 0
    while (SystemClock.uptimeMillis() < fin && dessin < DESSIN_ATTENDU) {
      SystemClock.sleep(1000)
      lecteur.acquireLatestImage()?.use { image ->
        val plan = image.planes[0]
        val rendu = Bitmap.createBitmap(plan.rowStride / plan.pixelStride, HAUTEUR, Bitmap.Config.ARGB_8888)
        rendu.copyPixelsFromBuffer(plan.buffer)
        dessin = partDessinee(rendu)
        File(contexte.getExternalFilesDir(null), "voiture.png").outputStream().use { rendu.compress(Bitmap.CompressFormat.PNG, 100, it) }
      }
    }
    return dessin
  }

  private fun partDessinee(rendu: Bitmap): Int {
    val sansAttribution = HAUTEUR * 3 / 4
    val points = IntArray(LARGEUR * sansAttribution)
    rendu.getPixels(points, 0, LARGEUR, 0, 0, LARGEUR, sansAttribution)
    val fond = points.toList().groupingBy { it }.eachCount().values.max()
    return 100 - 100 * fond / points.size
  }
}
