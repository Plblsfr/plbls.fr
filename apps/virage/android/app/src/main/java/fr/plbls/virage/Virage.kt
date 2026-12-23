package fr.plbls.virage

import android.Manifest
import android.annotation.SuppressLint
import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.Looper
import androidx.core.location.LocationListenerCompat
import androidx.core.location.LocationManagerCompat
import androidx.core.location.LocationRequestCompat
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.shareIn
import org.maplibre.android.MapLibre

private const val DEPLACEMENT_M = 5

class Virage : Application() {
  val session by lazy { Session(this) }
  val reglages by lazy { Reglages(this) }
  val modeles by lazy { Modeles(this, reglages.modele) }
  val carnet by lazy { Carnet(this) }
  val enRoute = MutableStateFlow<EnRoute?>(null)
  val guidage = MutableStateFlow<Guidage?>(null)
  val bulletin = MutableStateFlow<Bulletin?>(null)
  val vitesse = MutableStateFlow<Vitesse?>(null)
  val rue = MutableStateFlow("")
  val proche = MutableStateFlow<Proche?>(null)
  val retardS = MutableStateFlow(0)
  val fermeture = MutableStateFlow(false)
  val proposition = MutableStateFlow<Proposition?>(null)
  val portee = CoroutineScope(SupervisorJob() + Dispatchers.Main)
  var suivie: Ligne? = null
  var parcouru = 0.0
  var enVoiture = false
  var etapeRestante: Lieu? = null
    set(etape) {
      field = etape
      carnet.retenirEtape(etape)
    }
  val secours by lazy { Secours(File(noBackupFilesDir, "carte-routiere")) }
  val voix by lazy { Voix(this) }
  val positions: SharedFlow<Location> by lazy {
    suivrePosition().shareIn(
      portee,
      SharingStarted.WhileSubscribed(replayExpirationMillis = 0),
      replay = 1,
    )
  }

  val acces by lazy { combine(session.connecte, ServiceTrajet.enCours, ::ouvert).distinctUntilChanged() }

  fun accessible() = ouvert(session.connecte.value, ServiceTrajet.enCours.value)

  override fun onCreate() {
    super.onCreate()
    MapLibre.getInstance(this)
  }

  @SuppressLint("MissingPermission")
  private fun suivrePosition() = callbackFlow<Location> {
    val service = getSystemService(LocationManager::class.java)
    val fournisseur = fournisseur(service.allProviders)
    var precedente: Location? = null
    val ecouteur = LocationListenerCompat {
      precedente = it.apply { precedente?.let(::garderLeCap) }
      trySend(it)
    }
    if (positionAutorisee() && fournisseur != null) {
      LocationManagerCompat.requestLocationUpdates(
        service,
        fournisseur,
        LocationRequestCompat.Builder(1000).setQuality(LocationRequestCompat.QUALITY_HIGH_ACCURACY).build(),
        ecouteur,
        Looper.getMainLooper(),
      )
    }
    awaitClose { LocationManagerCompat.removeUpdates(service, ecouteur) }
  }
}

fun ouvert(connecte: Boolean, trajetEnCours: Boolean) = connecte || trajetEnCours

private fun Location.garderLeCap(precedente: Location) {
  if (hasBearing()) return
  bearing = if (precedente.distanceTo(this) > DEPLACEMENT_M) precedente.bearingTo(this) else precedente.bearing
}

fun fournisseur(disponibles: List<String>, api: Int = Build.VERSION.SDK_INT): String? =
  listOfNotNull(LocationManager.FUSED_PROVIDER.takeIf { api >= Build.VERSION_CODES.S }, LocationManager.GPS_PROVIDER)
    .firstOrNull(disponibles::contains)

fun Context.positionAutorisee() =
  checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

val Context.virage get() = applicationContext as Virage
