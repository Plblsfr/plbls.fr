package fr.plbls.virage

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import android.graphics.drawable.BitmapDrawable
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.ByteArrayOutputStream
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

private const val DELAI_MS = 60_000L
private const val STABILISATION_MS = 3_000L

@RunWith(AndroidJUnit4::class)
class ServiceTrajetTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val notifications = contexte.getSystemService(NotificationManager::class.java)

  @After
  fun ranger() = ServiceTrajet.arreter(contexte)

  @Test
  fun arreterDansLAppliRetireLaNotification() {
    rouler()
    instrumentation.runOnMainSync { ServiceTrajet.arreter(contexte) }
    verifierLArret()
  }

  @Test
  fun arreterDepuisLaNotificationLaRetire() {
    rouler()
    notifications.activeNotifications.single().notification.actions.single().actionIntent.send()
    verifierLArret()
  }

  @Test
  fun laNotificationMontreLaManoeuvreEtLArrivee() {
    rouler()
    attendre { notifications.activeNotifications.single().notification.extras.getString(Notification.EXTRA_TITLE) == "250\u00a0m, Rue de Rivoli" }
    val notification = notifications.activeNotifications.single().notification
    assertEquals("Arrivée ${texteHeure(1_798_000_000_000)} · 8\u00a0min · 3,2\u00a0km", notification.extras.getString(Notification.EXTRA_TEXT))
    val dessin = (notification.getLargeIcon().loadDrawable(contexte) as BitmapDrawable).bitmap
    val rose = contexte.getColor(R.color.rose_signe)
    assertTrue((0 until dessin.width).any { x -> (0 until dessin.height).any { y -> dessin.getPixel(x, y) == rose } })
  }

  @Test
  fun laDestinationResteAReprendreApresLeDebranchement() {
    rouler()
    val route = EnRoute(Lieu("Lyon", "", 45.76, 4.84), etape = Lieu("Station", "", 46.1, 4.7))
    instrumentation.runOnMainSync {
      contexte.virage.partir(route)
      ServiceTrajet.arreter(contexte)
    }
    verifierLArret()
    assertNull(contexte.virage.enRoute.value)
    assertEquals(route, contexte.virage.carnet.reprise.value?.route)
    assertEquals(false, contexte.virage.carnet.reprise.value?.enCours)
    contexte.virage.carnet.oublier()
  }

  @Test
  fun leJournalRaconteLaConduite() {
    attendre { !ServiceTrajet.enCours.value }
    instrumentation.runOnMainSync { contexte.virage.journal.effacer() }
    rouler()
    instrumentation.runOnMainSync { ServiceTrajet.arreter(contexte) }
    verifierLArret()
    val lignes = ByteArrayOutputStream().also(contexte.virage.journal::copier).toString("UTF-8").trim().lines().map(::JSONObject)
    assertEquals("debut", lignes.first().getString("quoi"))
    assertEquals("fin", lignes.last().getString("quoi"))
  }

  private fun rouler() {
    notifications.cancelAll()
    instrumentation.uiAutomation.run {
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.POST_NOTIFICATIONS)
    }
    contexte.startActivity(Intent(contexte, EcranTelephone::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    SystemClock.sleep(STABILISATION_MS)
    instrumentation.runOnMainSync { ServiceTrajet.demarrer(contexte) }
    attendre { ServiceTrajet.enCours.value && notifications.activeNotifications.size == 1 }
    val virer = Manoeuvre(10, 1, 60.0, 0, "Rue de Rivoli", "", "", "", "")
    instrumentation.runOnMainSync { contexte.virage.guidage.value = Guidage(virer, null, 250, 3200, 480, 1_798_000_000_000, horsRoute = false, arrive = false) }
    SystemClock.sleep(STABILISATION_MS)
  }

  private fun verifierLArret() {
    attendre { !ServiceTrajet.enCours.value }
    SystemClock.sleep(STABILISATION_MS)
    assertEquals(0, notifications.activeNotifications.size)
  }

  private fun attendre(condition: () -> Boolean) {
    val fin = SystemClock.uptimeMillis() + DELAI_MS
    while (SystemClock.uptimeMillis() < fin && !condition()) SystemClock.sleep(200)
    assertTrue(condition())
  }
}
