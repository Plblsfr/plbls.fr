package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.car.app.navigation.model.Maneuver
import androidx.core.graphics.createBitmap
import androidx.core.graphics.drawable.IconCompat
import androidx.core.graphics.withRotation
import kotlin.math.roundToInt

private const val COTE_SIGNE = 24f
private const val SIGNE_DP = 64
private const val CENTRE = 12f
private const val RAYON = 4.5f
private const val POINTE = 1.8f
private const val PALE = 110
private const val ECART_BRANCHES = 60

class Signe(val icone: Int, val voiture: Int)

fun signe(type: Int) = when (type) {
  in 4..6 -> Signe(R.drawable.ic_arrivee, Maneuver.TYPE_DESTINATION)
  9 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_TURN_SLIGHT_RIGHT)
  2, 10 -> Signe(R.drawable.ic_virer_droite, Maneuver.TYPE_TURN_NORMAL_RIGHT)
  11 -> Signe(R.drawable.ic_serre_droite, Maneuver.TYPE_TURN_SHARP_RIGHT)
  12 -> Signe(R.drawable.ic_demi_tour, Maneuver.TYPE_U_TURN_RIGHT)
  13 -> Signe(R.drawable.ic_demi_tour, Maneuver.TYPE_U_TURN_LEFT)
  14 -> Signe(R.drawable.ic_serre_gauche, Maneuver.TYPE_TURN_SHARP_LEFT)
  3, 15 -> Signe(R.drawable.ic_virer_gauche, Maneuver.TYPE_TURN_NORMAL_LEFT)
  16 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_TURN_SLIGHT_LEFT)
  18 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_ON_RAMP_SLIGHT_RIGHT)
  19 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_ON_RAMP_SLIGHT_LEFT)
  20 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_OFF_RAMP_SLIGHT_RIGHT)
  21 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_OFF_RAMP_SLIGHT_LEFT)
  23 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_KEEP_RIGHT)
  24 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_KEEP_LEFT)
  25 -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_MERGE_SIDE_UNSPECIFIED)
  26 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_ENTER_CCW)
  27 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_EXIT_CCW)
  28 -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_FERRY_BOAT)
  37 -> Signe(R.drawable.ic_leger_droite, Maneuver.TYPE_MERGE_RIGHT)
  38 -> Signe(R.drawable.ic_leger_gauche, Maneuver.TYPE_MERGE_LEFT)
  else -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_STRAIGHT)
}

fun Context.titreConsigne(guidage: Guidage) = when {
  guidage.arrive -> getString(R.string.arrive)
  guidage.horsRoute -> getString(R.string.hors_route)
  else -> texteDistance(guidage.distanceM)
}

fun Context.texteConsigne(guidage: Guidage) = when {
  guidage.arrive -> virage.enRoute.value?.arrivee?.nom.orEmpty()
  guidage.horsRoute -> getString(if (guidage.rejoindre) R.string.rejoindre else R.string.recalcul)
  else -> texteManoeuvre(guidage.prochaine)
}

fun Context.texteManoeuvre(manoeuvre: Manoeuvre): String {
  if (manoeuvre.sortie == 0) return manoeuvre.nom
  val sortie = texteSortie(manoeuvre.sortie)
  return if (manoeuvre.nom.isEmpty()) sortie else "$sortie, ${manoeuvre.nom}"
}

fun Context.texteSortie(numero: Int) = getString(R.string.sortie, if (numero == 1) "1re" else "${numero}e")

fun Context.image(manoeuvre: Manoeuvre): IconCompat =
  manoeuvre.angle?.let { IconCompat.createWithBitmap(dessinerRond(it)) } ?: IconCompat.createWithResource(this, signe(manoeuvre.type).icone)

private fun Context.dessinerRond(angle: Int): Bitmap {
  val cote = (SIGNE_DP * resources.displayMetrics.density).roundToInt()
  val dessin = createBitmap(cote, cote)
  val pinceau = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = Color.WHITE
    style = Paint.Style.STROKE
    strokeWidth = 2.4f
    strokeCap = Paint.Cap.ROUND
    strokeJoin = Paint.Join.ROUND
  }
  val tourne = angle.coerceIn(ECART_BRANCHES, 360 - ECART_BRANCHES).toFloat()
  Canvas(dessin).apply {
    scale(cote / COTE_SIGNE, cote / COTE_SIGNE)
    pinceau.alpha = PALE
    drawArc(CENTRE - RAYON, CENTRE - RAYON, CENTRE + RAYON, CENTRE + RAYON, 90f, 360 - tourne, false, pinceau)
    pinceau.alpha = 255
    drawArc(CENTRE - RAYON, CENTRE - RAYON, CENTRE + RAYON, CENTRE + RAYON, 90f, -tourne, false, pinceau)
    drawLine(CENTRE, CENTRE + RAYON, CENTRE, COTE_SIGNE - 1.5f, pinceau)
    withRotation(180 - tourne, CENTRE, CENTRE) {
      drawLine(CENTRE, CENTRE - RAYON, CENTRE, 1.5f, pinceau)
      drawLine(CENTRE - POINTE, 1.5f + POINTE, CENTRE, 1.5f, pinceau)
      drawLine(CENTRE + POINTE, 1.5f + POINTE, CENTRE, 1.5f, pinceau)
    }
  }
  return dessin
}

fun Context.texteProche(proche: Proche) = when {
  !proche.dedans -> texteDistance(proche.distanceM)
  proche.resteM > 0 -> getString(R.string.encore, texteDistance(proche.resteM))
  else -> ""
}
