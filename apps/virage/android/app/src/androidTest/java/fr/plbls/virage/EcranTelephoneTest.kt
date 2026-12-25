package fr.plbls.virage

import android.Manifest
import android.content.Intent
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.widget.TextView
import androidx.core.view.allViews
import androidx.core.view.isVisible
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

private const val DELAI_MS = 60_000L
private const val PAUSE_MS = 2_000L
private const val PASSAGES_AU_REPOS = 3

@RunWith(AndroidJUnit4::class)
class EcranTelephoneTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val virage = contexte.virage
  private val lyon = Lieu("Lyon", "", 45.76, 4.84)
  private var ouvert: EcranTelephone? = null

  @Before
  fun rouler() {
    instrumentation.uiAutomation.run {
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.POST_NOTIFICATIONS)
    }
    virage.session.connecte.value = true
    contexte.startActivity(Intent(contexte, EcranTelephone::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    attendre {
      surLEcran { ouvert = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).firstNotNullOfOrNull { it as? EcranTelephone } }
      ouvert != null
    }
    surLEcran { virage.partir(EnRoute(lyon)) }
    attendre { ServiceTrajet.enCours.value }
  }

  @After
  fun ranger() {
    surLEcran {
      ServiceTrajet.arreter(contexte)
      virage.carnet.oublier()
      virage.atteinte.value = null
      ouvert?.finish()
    }
  }

  @Test
  fun laConsigneResteVisiblePendantLaRecherche() {
    guider(arrive = false)
    surLEcran { vue(R.id.chercher).performClick() }
    attendre { vue(R.id.resultats).isShown }
    surLEcran {
      assertEquals(listOf(true, true, true, false), listOf(R.id.consigne, R.id.vide, R.id.raccourcis_recherche, R.id.ensuite).map { vue(it).isShown })
      assertEquals("250\u00a0m", texte(R.id.dans))
    }
  }

  @Test
  fun choisirUnLieuFermeLaSaisie() {
    surLEcran { vue(R.id.chercher).performClick() }
    attendre { vue(R.id.lieux).isShown }
    surLEcran { (vue(R.id.lieux) as ViewGroup).getChildAt(0).performClick() }
    attendre { vue(R.id.retour).isShown }
    surLEcran { assertEquals(false, vue(R.id.recherche).hasFocus()) }
  }

  @Test
  fun lAccueilOublieLHeureDArriveeEtProposeDeSeGarer() {
    guider(arrive = true)
    surLEcran { ServiceTrajet.arreter(contexte) }
    attendre { !ServiceTrajet.enCours.value && virage.guidage.value == null }
    surLEcran {
      assertEquals(contexte.getString(R.string.arrive) to "Lyon", texte(R.id.titre) to texte(R.id.detail))
      assertEquals(listOf(true, true, false, false), listOf(R.id.garer, R.id.libre, R.id.arreter, R.id.reprendre).map { vue(it).isVisible })
    }
  }

  @Test
  fun lArretVouluGardeLaDestination() {
    guider(arrive = false)
    surLEcran { vue(R.id.arreter_trajet).performClick() }
    attendre { !ServiceTrajet.enCours.value && vue(R.id.reprendre).isVisible }
    surLEcran {
      assertEquals(listOf(true, false, false, false), listOf(R.id.aller, R.id.entete, R.id.garer, R.id.arreter).map { vue(it).isShown })
    }
  }

  @Test
  fun leLecteurDEcranAnnonceUneFoisChaqueManoeuvreChaqueAlerteEtLeDetour() {
    val annonces = mutableListOf<String>()
    attendre { contexte.getSystemService(AccessibilityManager::class.java).isEnabled }
    surLEcran {
      vue(R.id.racine).allViews.filter { it.accessibilityLiveRegion != View.ACCESSIBILITY_LIVE_REGION_NONE }.forEach { vue ->
        vue.accessibilityDelegate = object : View.AccessibilityDelegate() {
          override fun sendAccessibilityEventUnchecked(hote: View, evenement: AccessibilityEvent) {
            if (hote.isShown) annonces += "${hote.contentDescription}"
            super.sendAccessibilityEventUnchecked(hote, evenement)
          }
        }
      }
    }
    fun annoncer(nombre: Int, faire: () -> Unit) = attendre {
      surLEcran(faire)
      annonces.size == nombre
    }
    fun signaler(id: String, distanceM: Int) {
      virage.proche.value = Proche(Alerte(id, "accident", "Accident", emptyList()), distanceM, 500)
    }
    listOf(250, 240, 230).forEach {
      guider(arrive = false, distanceM = it)
      attendre { texte(R.id.dans) == texteDistance(it) }
    }
    annoncer(2) { signaler("a", 800) }
    surLEcran { signaler("a", 700) }
    attendre { texte(R.id.alerte_distance) == texteDistance(700) }
    annoncer(3) { signaler("b", 900) }
    val detour = Proposition(EnRoute(lyon, Trajet("rapide", emptyList(), 5000, 600, emptyList(), 0, false, 0)), 480, false)
    annoncer(4) {
      virage.proche.value = null
      virage.proposition.value = detour
    }
    SystemClock.sleep(PAUSE_MS)
    surLEcran { virage.proposition.value = null }
    guider(arrive = true)
    attendre { texte(R.id.dans) == contexte.getString(R.string.arrive) }
    val offre = listOf(contexte.getString(R.string.prendre), contexte.arriveeOffre(detour), contexte.texteOffre(detour)).joinToString(", ")
    surLEcran { assertEquals(listOf("Tourne à droite.", "Accident", "Accident", offre, contexte.getString(R.string.arrive)), annonces) }
  }

  @Test
  fun lEcranSeReposeQuandRienNeChange() {
    guider(arrive = false)
    SystemClock.sleep(PAUSE_MS)
    var passages = 0
    surLEcran { vue(R.id.racine).addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> passages++ } }
    SystemClock.sleep(PAUSE_MS)
    surLEcran { assertTrue("$passages passages", passages <= PASSAGES_AU_REPOS) }
  }

  private fun guider(arrive: Boolean, distanceM: Int = 250) = surLEcran {
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de Rivoli", "Tourne à droite.", "", "", "")
    virage.guidage.value = Guidage(virer, virer, distanceM, if (arrive) 10 else 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = arrive)
  }

  private fun surLEcran(faire: () -> Unit) = instrumentation.runOnMainSync(faire)

  private fun vue(id: Int): View = ouvert!!.findViewById(id)

  private fun texte(id: Int) = (vue(id) as TextView).text.toString()

  private fun attendre(condition: () -> Boolean) {
    val fin = SystemClock.uptimeMillis() + DELAI_MS
    while (SystemClock.uptimeMillis() < fin && !condition()) SystemClock.sleep(200)
    assertTrue(condition())
  }
}
