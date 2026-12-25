package fr.plbls.virage

import android.Manifest
import android.content.Intent
import android.net.Uri
import androidx.car.app.CarContext
import androidx.car.app.HandshakeInfo
import androidx.car.app.Screen
import androidx.car.app.model.ListTemplate
import androidx.car.app.model.Row
import androidx.car.app.model.SearchTemplate
import androidx.car.app.navigation.model.MapWithContentTemplate
import androidx.car.app.navigation.model.MessageInfo
import androidx.car.app.navigation.model.NavigationTemplate
import androidx.car.app.testing.ScreenController
import androidx.car.app.testing.SessionController
import androidx.car.app.testing.TestCarContext
import androidx.car.app.testing.TestScreenManager
import androidx.car.app.versioning.CarAppApiLevels
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class UsageVoitureTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val virage = contexte.virage
  private val gare = Lieu("Gare d'Annecy", "74000, Annecy", 45.9019, 6.1219)
  private val proposition = Proposition(EnRoute(gare), 480, false)

  @Before
  fun preparer() {
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
    instrumentation.uiAutomation.grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
    virage.session.connecte.value = true
    ranger()
  }

  @After
  fun ranger() = instrumentation.runOnMainSync {
    ServiceTrajet.arreter(contexte)
    virage.enRoute.value = null
    virage.guidage.value = null
    virage.proposition.value = null
    virage.gpsPerdu.value = false
    Repere.entries.forEach { repere -> virage.carnet.lieux(repere).forEach { virage.carnet.retirer(repere, it) } }
    virage.carnet.oublier()
  }

  @Test
  fun uneAutreAppliTrouveVirage() {
    listOf(Intent.ACTION_VIEW, CarContext.ACTION_NAVIGATE, "android.intent.action.NAVIGATE").forEach { action ->
      val trouvees = contexte.packageManager.queryIntentActivities(Intent(action, Uri.parse("geo:0,0?q=Annecy")).setPackage(contexte.packageName), 0)
      assertEquals(action, listOf(EcranTelephone::class.java.name), trouvees.map { it.activityInfo.name })
    }
  }

  @Test
  fun laVoitureOuvreLeLieuDemande() = instrumentation.runOnMainSync {
    val voiture = voiture()
    val ecrans = voiture.getCarService(TestScreenManager::class.java)
    val seance = SessionVoiture()
    val demande = demander("geo:45.9019,6.1219?q=Gare+d%27Annecy")
    SessionController(seance, voiture, demande)
    val cycle = voiture.lifecycleOwner.registry
    cycle.currentState = Lifecycle.State.CREATED
    ecrans.push(seance.onCreateScreen(demande))
    cycle.currentState = Lifecycle.State.RESUMED
    assertEquals(listOf(EcranVoiture::class, EcranTrajets::class), ecrans.screenStack.reversed().map { it::class })
    assertEquals("Gare d'Annecy", ((ecrans.top.onGetTemplate() as MapWithContentTemplate).contentTemplate as ListTemplate).header!!.title.toString())
    assertEquals("Gare d'Annecy", virage.apercu.value!!.arrivee.nom)
    seance.onNewIntent(demander("geo:0,0?q=12+rue+de+la+Gare,+Annecy"))
    assertEquals(listOf(EcranVoiture::class, EcranDestinations::class), ecrans.screenStack.reversed().map { it::class })
    assertEquals(null, virage.apercu.value)
    val recherche = ecrans.top.onGetTemplate() as SearchTemplate
    assertEquals("12 rue de la Gare, Annecy", recherche.initialSearchText)
    assertTrue(recherche.isLoading)
    seance.onNewIntent(Intent(Intent.ACTION_MAIN))
    assertEquals(2, ecrans.screenStack.size)
    virage.session.connecte.value = false
    seance.onNewIntent(demander("geo:45.9019,6.1219"))
    assertEquals(EcranDestinations::class, ecrans.top::class)
    cycle.currentState = Lifecycle.State.DESTROYED
  }

  @Test
  fun laPremiereListeNeMontreQueCeQuiMeneQuelquePart() = instrumentation.runOnMainSync {
    val voiture = voiture()
    fun lignes(vise: Lieu? = null) = titres(EcranDestinations(voiture, vise))
    assertEquals(listOf("Carburant", "Recharge"), lignes())
    virage.carnet.garder(Repere.MAISON, gare)
    listOf("Parc", "Lac").forEachIndexed { i, nom -> virage.carnet.garder(Repere.FAVORI, Lieu(nom, "", 45.8 + i, 6.1)) }
    virage.carnet.noter(Lieu("Château", "", 45.7, 6.0))
    assertEquals(listOf("Maison", "Favoris", "Carburant", "Recharge", "Château"), lignes())
    assertEquals(listOf("Place", "Maison", "Favoris", "Carburant", "Recharge", "Château"), lignes(Lieu("Place", "", 45.6, 6.0)))
    virage.enRoute.value = EnRoute(gare)
    virage.proposition.value = proposition
    assertEquals(listOf("Autre trajet", "Maison", "Favoris", "Château"), lignes())
  }

  @Test
  fun laConsigneDitQueLaPositionEstEstimee() = instrumentation.runOnMainSync {
    val ecran = EcranVoiture(voiture())
    val controle = ScreenController(ecran)
    controle.moveToState(Lifecycle.State.CREATED)
    fun modele() = ecran.onGetTemplate() as NavigationTemplate
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de la Gare", "", "", "", "")
    virage.guidage.value = Guidage(virer, null, 800, 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = false)
    virage.gpsPerdu.value = true
    assertEquals("GPS perdu, position estimée|Dans environ 800\u00a0m, Rue de la Gare", modele().message())
    virage.guidage.value = virage.guidage.value!!.copy(horsRoute = true)
    assertEquals("GPS perdu|Hors du trajet", modele().message())
    assertEquals(listOf("Où aller", null, null, null), modele().actionStrip!!.actions.map { it.title?.toString() })
    controle.moveToState(Lifecycle.State.DESTROYED)
  }

  private fun NavigationTemplate.message() = (navigationInfo as MessageInfo).run { "$title|$text" }

  private fun titres(ecran: Screen) = (ecran.onGetTemplate() as SearchTemplate).itemList!!.items.map { (it as Row).title.toString() }

  private fun demander(adresse: String) = Intent(CarContext.ACTION_NAVIGATE, Uri.parse(adresse))

  private fun voiture() = TestCarContext.createCarContext(contexte).apply { updateHandshakeInfo(HandshakeInfo(contexte.packageName, CarAppApiLevels.LEVEL_7)) }
}
