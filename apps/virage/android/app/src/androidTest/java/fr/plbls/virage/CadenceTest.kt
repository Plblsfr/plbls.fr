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
import kotlin.math.abs
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.location.modes.CameraMode
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.geojson.Point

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

  @Test
  fun laPartieParcourueSuitLaFleche() {
    listOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION).forEach {
      instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, it)
    }
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    lecteur.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(contexte.mainLooper))
    val virage = contexte.virage
    val ligne = Ligne((0..40).map { Point.fromLngLat(2.3376, latitudeVoiture + it * 50 / METRES_PAR_DEGRE) })
    val trajet = Trajet("rapide", ligne.points, 2000, 200, emptyList(), 0, false, 0)
    val ecarts = mutableListOf<Double>()
    val fleches = mutableSetOf<Double>()
    var mesurer = false
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    instrumentation.runOnMainSync {
      virage.session.connecte.value = false
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte.createConfigurationContext(Configuration().apply { densityDpi = DENSITE })))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      val carte = lire<Carte>(ecran, "carte")
      carte.tracer(listOf(trajet))
      carte.guider(true)
      carte.vue.children.filterIsInstance<MapView>().single()
        .addOnDidFinishRenderingFrameListener(MapView.OnDidFinishRenderingFrameListener { _, _, _ ->
          val fleche = lire<MapLibreMap?>(carte, "moteur")?.locationComponent?.takeIf { it.isLocationComponentActivated }?.userLocation
          if (mesurer && fleche != null) {
            val bout = (lire<List<Point>>(carte, "queue").ifEmpty { lire(carte, "fait") }).last()
            fleches += fleche.latitude
            ecarts += ecart(bout, Point.fromLngLat(fleche.longitude, fleche.latitude))
          }
        })
    }
    val depart = latitudeVoiture
    fun rouler(secondes: Int, vitesse: Float) = repeat(secondes) {
      latitudeVoiture += vitesse / METRES_PAR_DEGRE
      instrumentation.runOnMainSync {
        virage.suivie = ligne
        virage.parcouru = (latitudeVoiture - depart) * METRES_PAR_DEGRE
        ecran.placer(position(vitesse))
      }
      SystemClock.sleep(1000)
    }
    rouler(CHARGEMENT_S, METRES_PAR_S)
    instrumentation.runOnMainSync { mesurer = true }
    rouler(MESURE_S, METRES_PAR_S)
    instrumentation.runOnMainSync {
      mesurer = false
      virage.suivie = null
      controle.moveToState(Lifecycle.State.DESTROYED)
    }
    val pire = ecarts.max()
    Log.i("CadenceTest", "${ecarts.size} images, ${fleches.size} positions de la flèche, écart moyen ${ecarts.average()} m, pire $pire m")
    assertTrue("$pire m entre la flèche et la partie parcourue", pire < METRES_PAR_S / 3)
  }

  @Test
  fun laFlechePrendSaPlaceQuandLeCadrageChangeEnPleinMouvement() {
    listOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION).forEach {
      instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, it)
    }
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    lecteur.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(contexte.mainLooper))
    val toutDroit = listOf(0.0 to 0.0, 0.0 to 300.0)
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    lateinit var carte: Carte
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = false
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte.createConfigurationContext(Configuration().apply { densityDpi = DENSITE })))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      carte = lire(ecran, "carte")
    }
    var secondes = 0
    while (!carte.suit() && secondes++ < CHARGEMENT_S) compter(ecran, 1, 0f)
    compter(ecran, MESURE_S, 0f)
    instrumentation.runOnMainSync {
      assertTrue("la carte ne suit pas la voiture", carte.suit())
      carte.guider(true)
    }
    repeat(MESURE_S) {
      instrumentation.runOnMainSync { carte.montrerLaSuite(toutDroit) }
      SystemClock.sleep(1000)
    }
    var ecart = 0.0
    instrumentation.runOnMainSync {
      val bords = lire<Rect>(carte, "marges")
      val zone = Zone(bords.left, bords.top, LARGEUR - bords.right, HAUTEUR - bords.bottom)
      val voulues = cadrer(toutDroit, zone, HAUTEUR, latitudeVoiture, 1f).marges(LARGEUR, HAUTEUR)
      val posees = lire<MapLibreMap>(carte, "moteur").cameraPosition.padding!!
      ecart = voulues.zip(posees).maxOf { (voulue, posee) -> abs(voulue - posee) }
      controle.moveToState(Lifecycle.State.DESTROYED)
    }
    Log.i("CadenceTest", "$ecart px entre les marges voulues et celles de la carte")
    assertTrue("$ecart px entre les marges voulues et celles de la carte", ecart < 1)
  }

  @Test
  fun deuxRecentragesDAffileeGardentLeZoomDuGuidage() {
    listOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION).forEach {
      instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, it)
    }
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    lecteur.setOnImageAvailableListener({ it.acquireLatestImage()?.close() }, Handler(contexte.mainLooper))
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    lateinit var carte: Carte
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = false
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte.createConfigurationContext(Configuration().apply { densityDpi = DENSITE })))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      carte = lire(ecran, "carte")
    }
    var secondes = 0
    while (!carte.suit() && secondes++ < CHARGEMENT_S) compter(ecran, 1, 0f)
    compter(ecran, MESURE_S, 0f)
    instrumentation.runOnMainSync {
      val moteur = lire<MapLibreMap>(carte, "moteur")
      carte.guider(true)
      moteur.locationComponent.cameraMode = CameraMode.NONE
      moteur.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(46.6, 2.4), 5.0))
      carte.recentrer()
      latitudeVoiture += METRES_PAR_S / METRES_PAR_DEGRE
      ecran.placer(position(METRES_PAR_S))
      carte.recentrer()
    }
    var zoom = 0.0
    secondes = 0
    while (zoom < ZOOM_GUIDE - 0.1 && secondes++ < MESURE_S) {
      SystemClock.sleep(1000)
      instrumentation.runOnMainSync { zoom = lire<MapLibreMap>(carte, "moteur").cameraPosition.zoom }
    }
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
    assertTrue("zoom $zoom au lieu de $ZOOM_GUIDE", zoom >= ZOOM_GUIDE - 0.1)
  }

  @Suppress("UNCHECKED_CAST")
  private fun <T> lire(objet: Any, champ: String) = objet.javaClass.getDeclaredField(champ).apply { isAccessible = true }.get(objet) as T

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
