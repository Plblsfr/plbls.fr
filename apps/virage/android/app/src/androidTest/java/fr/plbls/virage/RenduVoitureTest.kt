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
import androidx.car.app.OnDoneCallback
import androidx.car.app.SurfaceContainer
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.MessageTemplate
import androidx.car.app.model.Row
import androidx.car.app.model.SearchTemplate
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.car.app.navigation.model.RoutingInfo
import androidx.car.app.testing.ScreenController
import androidx.car.app.testing.TestCarContext
import androidx.car.app.testing.TestScreenManager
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
private const val BREST_LON = -4.479738
private const val BREST_LAT = 48.407814
private val TRAJET_BREST = listOf(
  -4.479774 to 48.408118, -4.47982 to 48.408289, -4.480102 to 48.408753, -4.480196 to 48.40889, -4.480326 to 48.409034,
  -4.480468 to 48.40913, -4.480658 to 48.409208, -4.480897 to 48.409276, -4.482246 to 48.409299, -4.482447 to 48.409339,
  -4.482612 to 48.409454, -4.482613 to 48.409589, -4.482208 to 48.410242, -4.481975 to 48.410657, -4.481864 to 48.410818,
  -4.480897 to 48.412258, -4.480776 to 48.412438, -4.480546 to 48.412724, -4.480392 to 48.412949, -4.480294 to 48.413089,
)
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
    lateinit var voiture: TestCarContext
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = true
      voiture = TestCarContext.createCarContext(contexte.createConfigurationContext(ecranDeVoiture))
      voiture.updateHandshakeInfo(HandshakeInfo(contexte.packageName, CarAppApiLevels.LEVEL_5))
      ecran = EcranVoiture(voiture)
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      voiture.lifecycleOwner.registry.currentState = Lifecycle.State.RESUMED
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      assertTrue(ecran.onGetTemplate() is NavigationTemplate)
    }
    instrumentation.runOnMainSync {
      ecran.onStableAreaChanged(Rect(0, 0, LARGEUR, HAUTEUR))
      ecran.placer(paris())
    }
    attendre(lecteur, 240_000)
    fun proposes() = ouAller(ecran, voiture).titres().also { voiture.getCarService(TestScreenManager::class.java).popToRoot() }
    instrumentation.runOnMainSync {
      ecran.onClick(LARGEUR / 2f, HAUTEUR / 2f)
      assertEquals(listOf("Carburant", "Recharge"), proposes())
      ecran.onScroll(30f, 0f)
      ecran.onClick(LARGEUR / 2f, HAUTEUR / 2f)
      assertEquals(listOf(contexte.getString(R.string.point_carte), "Carburant", "Recharge"), proposes())
    }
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
  fun laVoitureRenvoieAuTelephoneSansConnexion() {
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    instrumentation.runOnMainSync { ServiceTrajet.arreter(contexte) }
    val fin = SystemClock.uptimeMillis() + 60_000
    while (SystemClock.uptimeMillis() < fin && ServiceTrajet.enCours.value) SystemClock.sleep(200)
    instrumentation.runOnMainSync {
      val connecte = contexte.virage.session.connecte
      connecte.value = false
      val ecran = EcranVoiture(TestCarContext.createCarContext(contexte))
      val controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      assertEquals(contexte.getString(R.string.connexion_voiture), (ecran.onGetTemplate() as MessageTemplate).message.toString())
      connecte.value = true
      assertTrue(ecran.onGetTemplate() is NavigationTemplate)
      controle.moveToState(Lifecycle.State.DESTROYED)
    }
  }

  @Test
  fun leGuidageSAfficheDansLaVoiture() {
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de Rivoli", "", "", "", "")
    val finir = virer.copy(type = 4, nom = "Arrivée")
    val sortir = virer.copy(type = 20, nom = "Lyon", numero = "12", voies = listOf(Voie(2, 0), Voie(34, 32), Voie(32, 32)))
    val etape = Guidage(virer, finir, 250, 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = false)
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = true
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
      val destinations = ouAller(ecran, voiture)
      assertEquals(listOf("12 Rue Gay-Lussac", "Carburant", "Recharge"), destinations.titres())
      val stations = EcranStations(voiture).onGetTemplate() as ListTemplate
      assertEquals(contexte.getString(R.string.trajet_fini), stations.singleList!!.noItemsMessage.toString())
      contexte.virage.guidage.value = etape.copy(prochaine = sortir)
      ecran.annoncer(contexte.virage.guidage.value)
      val sortie = (consigne() as RoutingInfo).currentStep!!
      assertEquals("Sortie 12, Lyon", sortie.cue.toString())
      assertEquals(listOf(listOf(false), listOf(false, true), listOf(true)), sortie.lanes.map { voie -> voie.directions.map { it.isRecommended } })
      contexte.virage.guidage.value = etape.copy(horsRoute = true)
      assertTrue((consigne() as RoutingInfo).isLoading)
      contexte.virage.guidage.value = null
      ecran.annoncer(null)
      controle.moveToState(Lifecycle.State.DESTROYED)
    }
  }

  @Test
  fun leCadrageMontreLeRondPoint() {
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    val points = listOf(BREST_LON to BREST_LAT) + TRAJET_BREST
    val ligne = Ligne(points.map { (longitude, latitude) -> Point.fromLngLat(longitude, latitude) })
    val entrer = Manoeuvre(26, 1, 60.0, 1, "Avenue Georges Pompidou", "", "", "", "", "Rue Jules Lesven", 60)
    val trajet = Trajet("rapide", ligne.points, 800, 90, emptyList(), 0, false, 0)
    val lecteur = ImageReader.newInstance(LARGEUR, HAUTEUR, PixelFormat.RGBA_8888, 3)
    val virage = contexte.virage
    lateinit var ecran: EcranVoiture
    lateinit var controle: ScreenController
    fun placer() = instrumentation.runOnMainSync {
      virage.enRoute.value = EnRoute(Lieu("Rennes", "", 48.11, -1.68), trajet)
      virage.suivie = ligne
      virage.parcouru = 0.0
      virage.guidage.value = Guidage(entrer, null, 290, 278_800, 10_920, 1_798_000_000_000, horsRoute = false, arrive = false, Limite(30), "Rue Jules Lesven")
      virage.rue.value = "Rue Jules Lesven"
      virage.vitesse.value = Vitesse(30)
      ecran.placer(paris().apply { latitude = BREST_LAT; longitude = BREST_LON; bearing = 355f })
    }
    listOf(Reglage.GRANDS_NOMS, Reglage.NOM_RUE).forEach { virage.reglages[it] = true }
    instrumentation.runOnMainSync {
      contexte.virage.session.connecte.value = true
      ecran = EcranVoiture(TestCarContext.createCarContext(contexte.createConfigurationContext(ecranDeVoiture)))
      controle = ScreenController(ecran)
      controle.moveToState(Lifecycle.State.RESUMED)
      ecran.onSurfaceAvailable(SurfaceContainer(lecteur.surface, LARGEUR, HAUTEUR, DENSITE))
      ecran.onStableAreaChanged(Rect(LARGEUR * 2 / 5, 0, LARGEUR * 9 / 10, HAUTEUR))
      ecran.onVisibleAreaChanged(Rect(LARGEUR * 2 / 5, 0, LARGEUR, HAUTEUR))
    }
    placer()
    val dessin = attendre(lecteur, 240_000)
    repeat(10) {
      placer()
      SystemClock.sleep(2_000)
    }
    attendre(lecteur, 10_000)
    listOf(Reglage.GRANDS_NOMS, Reglage.NOM_RUE).forEach { virage.reglages[it] = false }
    instrumentation.runOnMainSync {
      val etape = ((ecran.onGetTemplate() as NavigationTemplate).navigationInfo as RoutingInfo).currentStep!!
      assertEquals("1re sortie, Avenue Georges Pompidou", etape.cue.toString())
      assertEquals(1, etape.maneuver!!.roundaboutExitNumber)
      assertEquals(60, etape.maneuver!!.roundaboutExitAngle)
      controle.moveToState(Lifecycle.State.DESTROYED)
      ServiceTrajet.arreter(contexte)
    }
    assertTrue("Carte absente : $dessin % de la surface dessinée", dessin >= DESSIN_ATTENDU)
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
        titres = (ecran.onGetTemplate() as SearchTemplate).titres()
      }
      return titres
    }
    val fin = SystemClock.uptimeMillis() + 60_000
    while (SystemClock.uptimeMillis() < fin && "Vitré" !in titres()) SystemClock.sleep(500)
    assertTrue("Vitré absent : ${titres()}", "Vitré" in titres())
    instrumentation.runOnMainSync { ecran.onSearchTextChanged("") }
    assertEquals(listOf("Carburant", "Recharge"), titres())
    instrumentation.runOnMainSync { controle.moveToState(Lifecycle.State.DESTROYED) }
  }

  private fun SearchTemplate.titres() = itemList?.items.orEmpty().map { (it as Row).title.toString() }

  private fun ouAller(ecran: EcranVoiture, voiture: TestCarContext): SearchTemplate {
    (ecran.onGetTemplate() as NavigationTemplate).actionStrip!!.actions.first().onClickDelegate!!.sendClick(object : OnDoneCallback {})
    return voiture.getCarService(TestScreenManager::class.java).screensPushed.last().onGetTemplate() as SearchTemplate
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
