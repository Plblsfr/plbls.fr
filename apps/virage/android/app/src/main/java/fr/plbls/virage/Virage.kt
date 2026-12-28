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
import android.os.SystemClock
import androidx.core.location.LocationListenerCompat
import androidx.core.location.LocationManagerCompat
import androidx.core.location.LocationRequestCompat
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.shareIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.maplibre.android.MapLibre
import org.maplibre.geojson.Point

private const val DEPLACEMENT_M = 5
private const val ESTIME = "estime"
private const val PERTE_MS = 3_000L
private const val PERTE_ARRET_MS = 10_000L
private const val ESTIME_MAX_MS = 3 * 60_000L
private const val FRAICHE_MS = 30_000L
private const val ATTENTE_POSITION_MS = 10_000L
private const val QUITTEE_M = 1000.0

class Virage : Application() {
  val journal by lazy { Journal(File(noBackupFilesDir, "journal")) }
  val session by lazy { Session(this) }
  val reglages by lazy { Reglages(this) }
  val modeles by lazy { Modeles(this, reglages.modele) }
  val carnet by lazy { Carnet(this) }
  val statistiques by lazy { Statistiques(this) }
  val enRoute = MutableStateFlow<EnRoute?>(null)
  val atteinte = MutableStateFlow<Lieu?>(null)
  val drapeau get() = enRoute.value?.arrivee ?: atteinte.value
  val guidage = MutableStateFlow<Guidage?>(null)
  val bulletin = MutableStateFlow<Bulletin?>(null)
  val contraires = MutableStateFlow(emptySet<String>())
  val vitesse = MutableStateFlow<Vitesse?>(null)
  val rue = MutableStateFlow("")
  val gpsPerdu = MutableStateFlow(false)
  val nuit = MutableStateFlow(false)
  val proche = MutableStateFlow<Proche?>(null)
  val circulation = Circulation()
  val proposition = MutableStateFlow<Proposition?>(null)
  val apercu = MutableStateFlow<Apercu?>(null)
  val portee = CoroutineScope(SupervisorJob() + Dispatchers.Main)
  var suivie: Ligne? = null
  var parcouru by circulation::parcouru
  val horizon = Horizon()
  var enVoiture = false
  var dernierRoulement = 0L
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
    val precedent = Thread.getDefaultUncaughtExceptionHandler()
    Thread.setDefaultUncaughtExceptionHandler { fil, panne ->
      try {
        journal.planter(panne)
      } finally {
        precedent?.uncaughtException(fil, panne)
      }
    }
  }

  @SuppressLint("MissingPermission")
  private fun suivrePosition() = callbackFlow<Location> {
    val service = getSystemService(LocationManager::class.java)
    val fournisseur = fournisseur(service.allProviders)
    var precedente: Location? = null
    var recue = 0L
    val ecouteur = LocationListenerCompat {
      if (precedente != null && suivie != null && !it.hasSpeed() && it.accuracy > IMPRECIS_M) return@LocationListenerCompat
      precedente = it.apply { precedente?.let(::garderLeCap) }
      recue = SystemClock.elapsedRealtime()
      gpsPerdu.value = false
      nuit.value = soleilCouche(it.latitude, it.longitude, System.currentTimeMillis()) && (nuit.value || ServiceTrajet.enCours.value)
      atteinte.update { lieu -> lieu?.takeIf { _ -> ecart(Point.fromLngLat(lieu.longitude, lieu.latitude), Point.fromLngLat(it.longitude, it.latitude)) < QUITTEE_M } }
      trySend(it)
    }
    launch {
      while (true) {
        delay(1000)
        val derniere = precedente ?: continue
        val age = SystemClock.elapsedRealtime() - recue
        if (!perdu(age, derniere.speed.toDouble())) continue
        gpsPerdu.value = true
        trySend(estimer(derniere, age))
      }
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
    awaitClose {
      LocationManagerCompat.removeUpdates(service, ecouteur)
      gpsPerdu.value = false
    }
  }

  private fun estimer(derniere: Location, age: Long) = Location(derniere).apply {
    provider = ESTIME
    val ligne = suivie?.takeIf { guidage.value?.horsRoute == false }
    if (ligne != null) {
      val point = ligne.point(parcouru)
      latitude = point.latitude()
      longitude = point.longitude()
      bearing = ligne.cap(parcouru).toFloat()
    }
    if (ligne != null && speed >= ARRET_VITESSE && age <= ESTIME_MAX_MS) elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
    else speed = 0f
  }

  suspend fun positionFraiche(): Location? = withTimeoutOrNull(ATTENTE_POSITION_MS) {
    positions.first { SystemClock.elapsedRealtimeNanos() - it.elapsedRealtimeNanos < FRAICHE_MS * 1_000_000 }
  } ?: positions.replayCache.lastOrNull()
}

fun perdu(age: Long, vitesse: Double) = age > if (vitesse < ARRET_VITESSE) PERTE_ARRET_MS else PERTE_MS

val Location.estimee get() = provider == ESTIME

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

fun Context.positionApproximative() =
  !positionAutorisee() && checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

val Context.virage get() = applicationContext as Virage
