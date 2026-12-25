package fr.plbls.virage

import android.animation.ValueAnimator
import android.graphics.Rect
import android.view.View
import android.view.animation.PathInterpolator
import androidx.core.view.doOnPreDraw

const val COULEUR_MS = 160L
const val PANNEAU_MS = 280L
const val TRACE_MS = 700L
const val OPAQUE = 255

val TRACER = PathInterpolator(0.65f, 0f, 0.35f, 1f)
val POSER = PathInterpolator(0.2f, 0f, 0f, 1f)

fun animer(duree: Long, courbe: PathInterpolator, retard: Long = 0, pas: (Float) -> Unit): ValueAnimator? {
  if (!ValueAnimator.areAnimatorsEnabled()) {
    pas(1f)
    return null
  }
  pas(0f)
  return ValueAnimator.ofFloat(0f, 1f).apply {
    duration = duree
    startDelay = retard
    interpolator = courbe
    addUpdateListener { pas(it.animatedValue as Float) }
    start()
  }
}

fun View.entrer(ecart: Float, opacite: Float = 0f) {
  if (!ValueAnimator.areAnimatorsEnabled()) return
  animate().cancel()
  alpha = opacite
  translationY = ecart
  animate().alpha(1f).translationY(0f).setDuration(PANNEAU_MS).setInterpolator(POSER)
}

fun View.recouvrir(fini: () -> Unit) = doOnPreDraw {
  animer(PANNEAU_MS, POSER) { part ->
    clipBounds = if (part < 1f) Rect(0, 0, (width * part).toInt(), height) else null
    if (part == 1f) fini()
  }
}
