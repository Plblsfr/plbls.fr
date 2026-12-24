package fr.plbls.virage

import android.content.Context
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.launch

private const val JOUR_MS = 86_400_000.0
private const val EPOQUE_J2000 = 10_957.5
private const val INCLINAISON_TERRE = 23.439
private const val BORD_DU_SOLEIL = -0.833

enum class Apparence(val titre: Int) { AUTOMATIQUE(R.string.apparence_auto), JOUR(R.string.apparence_jour), NUIT(R.string.apparence_nuit) }

fun Apparence.sombre(telephone: Boolean, nuit: Boolean) = when (this) {
  Apparence.AUTOMATIQUE -> telephone || nuit
  Apparence.JOUR -> false
  Apparence.NUIT -> true
}

fun soleilCouche(latitude: Double, longitude: Double, instant: Long): Boolean {
  fun radians(degres: Double) = Math.toRadians(degres)
  val jours = instant / JOUR_MS - EPOQUE_J2000
  val anomalie = radians(357.529 + 0.98560028 * jours)
  val ecliptique = radians(280.459 + 0.98564736 * jours + 1.915 * sin(anomalie) + 0.02 * sin(2 * anomalie))
  val declinaison = asin(sin(radians(INCLINAISON_TERRE)) * sin(ecliptique))
  val ascension = atan2(cos(radians(INCLINAISON_TERRE)) * sin(ecliptique), cos(ecliptique))
  val angle = radians(280.46062 + 360.98564737 * jours + longitude) - ascension
  val hauteur = asin(sin(radians(latitude)) * sin(declinaison) + cos(radians(latitude)) * cos(declinaison) * cos(angle))
  return hauteur < radians(BORD_DU_SOLEIL)
}

fun Virage.sombre() =
  reglages.apparence.sombre(resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES, nuit.value)

abstract class Ecran : ComponentActivity() {
  private var sombre = false

  override fun attachBaseContext(contexte: Context) {
    super.attachBaseContext(contexte)
    sombre = contexte.virage.sombre()
    applyOverrideConfiguration(Configuration().apply { uiMode = if (sombre) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO })
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    lifecycleScope.launch { repeatOnLifecycle(Lifecycle.State.STARTED) { virage.nuit.collect { suivreApparence() } } }
  }

  protected fun suivreApparence() {
    if (virage.sombre() != sombre) recreate()
  }
}
