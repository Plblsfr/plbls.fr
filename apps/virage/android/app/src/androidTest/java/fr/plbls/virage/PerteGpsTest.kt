package fr.plbls.virage

import android.Manifest
import android.content.Intent
import android.location.Location
import android.location.LocationManager
import android.location.provider.ProviderProperties
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.maplibre.geojson.Point

private const val VITESSE = 20.0
private const val SECONDES = 20
private const val TUNNEL_MS = 15_000L
private const val DELAI_MS = 60_000L
private const val NORD = 48.40
private const val EST = -4.48

@RunWith(AndroidJUnit4::class)
class PerteGpsTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val service = contexte.getSystemService(LocationManager::class.java)
  private val source = fournisseur(service.allProviders)!!

  @After
  fun ranger() {
    ServiceTrajet.arreter(contexte)
    contexte.virage.carnet.oublier()
    service.removeTestProvider(source)
  }

  @Test
  fun leTunnelNeFigePasLeGuidage() {
    instrumentation.uiAutomation.run {
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_COARSE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.ACCESS_FINE_LOCATION)
      grantRuntimePermission(contexte.packageName, Manifest.permission.POST_NOTIFICATIONS)
      ParcelFileDescriptor.AutoCloseInputStream(executeShellCommand("appops set ${contexte.packageName} android:mock_location allow")).use { it.readBytes() }
    }
    service.addTestProvider(source, false, false, false, false, true, true, true, ProviderProperties.POWER_USAGE_LOW, ProviderProperties.ACCURACY_FINE)
    service.setTestProviderEnabled(source, true)
    val virage = contexte.virage
    val trace = (0..5000 step 1000).map { Point.fromLngLat(EST, NORD + it / 111_195.0) }
    val manoeuvres = listOf(1 to 0, 10 to 3, 4 to 5).map { (type, debut) -> Manoeuvre(type, debut, 60.0, 0, "Rue de Siam", "", "", "", "") }
    contexte.startActivity(Intent(contexte, EcranTelephone::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    attendre { ServiceTrajet.enCours.value || lancer(virage, Trajet("rapide", trace, 5000, 250, emptyList(), 0, false, 0, manoeuvres)) }
    repeat(SECONDES) {
      service.setTestProviderLocation(source, ici(it * VITESSE))
      SystemClock.sleep(1000)
    }
    attendre { virage.parcouru > (SECONDES - 3) * VITESSE }
    assertFalse(virage.gpsPerdu.value)
    val entree = virage.parcouru
    SystemClock.sleep(TUNNEL_MS)
    assertTrue(virage.gpsPerdu.value)
    val avance = virage.parcouru - entree
    assertTrue("$avance m", avance in 0.6 * TUNNEL_MS / 1000 * VITESSE..1.3 * TUNNEL_MS / 1000 * VITESSE)
    assertFalse(virage.guidage.value!!.horsRoute)
    service.setTestProviderLocation(source, ici(entree + 400))
    attendre { !virage.gpsPerdu.value }
  }

  private fun lancer(virage: Virage, trajet: Trajet): Boolean {
    instrumentation.runOnMainSync { virage.partir(EnRoute(Lieu("Brest", "", trajet.trace.last().latitude(), EST), trajet)) }
    return false
  }

  private fun ici(metres: Double) = Location(source).apply {
    latitude = NORD + metres / 111_195
    longitude = EST
    accuracy = 5f
    bearing = 0f
    speed = VITESSE.toFloat()
    time = System.currentTimeMillis()
    elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
  }

  private fun attendre(condition: () -> Boolean) {
    val fin = SystemClock.uptimeMillis() + DELAI_MS
    while (SystemClock.uptimeMillis() < fin && !condition()) SystemClock.sleep(500)
    assertTrue(condition())
  }
}
