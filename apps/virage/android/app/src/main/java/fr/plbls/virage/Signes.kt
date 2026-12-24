package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import androidx.car.app.navigation.model.Lane
import androidx.car.app.navigation.model.LaneDirection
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

private const val VOIE_DP = 44
private const val COUDE = 13f
private const val DEMI_TOUR = 180f

private const val PASTILLE_DP = 34f
private const val BORD_PASTILLE_DP = 2f
private const val PART_MARGE = 0.2f

class Signe(val icone: Int, val voiture: Int)

class Branche(val bit: Int, val angle: Float, val voiture: Int)

private val BRANCHES = listOf(
  Branche(2, 0f, LaneDirection.SHAPE_STRAIGHT),
  Branche(4, -135f, LaneDirection.SHAPE_SHARP_LEFT),
  Branche(8, -90f, LaneDirection.SHAPE_NORMAL_LEFT),
  Branche(16, -45f, LaneDirection.SHAPE_SLIGHT_LEFT),
  Branche(32, 45f, LaneDirection.SHAPE_SLIGHT_RIGHT),
  Branche(64, 90f, LaneDirection.SHAPE_NORMAL_RIGHT),
  Branche(128, 135f, LaneDirection.SHAPE_SHARP_RIGHT),
  Branche(256, DEMI_TOUR, LaneDirection.SHAPE_U_TURN_LEFT),
)

enum class Nature(val icone: Int, val fond: Int = R.color.signal, val encre: Int = R.color.encre_signal) {
  ZONE_DANGER(R.drawable.ic_gendarme, R.color.zone, R.color.encre_zone),
  ACCIDENT(R.drawable.ic_accident),
  BOUCHON(R.drawable.ic_bouchon),
  TRAVAUX(R.drawable.ic_travaux),
  OBSTACLE(R.drawable.ic_obstacle),
  VEHICULE(R.drawable.ic_obstacle),
  FERMETURE(R.drawable.ic_ferme),
  VOIE_FERMEE(R.drawable.ic_ferme),
  METEO(R.drawable.ic_meteo),
  LIMITATION(R.drawable.ic_limitation),
}

fun nature(genre: String) = Nature.entries.find { it.name.equals(genre, ignoreCase = true) } ?: Nature.OBSTACLE

fun Context.pastille(nature: Nature, dp: Float = PASTILLE_DP): Bitmap {
  val densite = resources.displayMetrics.density
  val cote = (dp * densite).roundToInt()
  val marge = (PART_MARGE * cote).roundToInt()
  val pinceau = Paint(Paint.ANTI_ALIAS_FLAG)
  val dessin = createBitmap(cote, cote).also { it.density = resources.displayMetrics.densityDpi }
  Canvas(dessin).apply {
    pinceau.color = getColor(nature.encre)
    drawCircle(cote / 2f, cote / 2f, cote / 2f, pinceau)
    pinceau.color = getColor(nature.fond)
    drawCircle(cote / 2f, cote / 2f, cote / 2f - BORD_PASTILLE_DP * densite, pinceau)
    getDrawable(nature.icone)?.mutate()?.let {
      it.setTint(getColor(nature.encre))
      it.setBounds(marge, marge, cote - marge, cote - marge)
      it.draw(this)
    }
  }
  return dessin
}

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
  virage.gpsPerdu.value -> getString(R.string.environ, texteDistance(guidage.distanceM))
  else -> texteDistance(guidage.distanceM)
}

fun Context.texteConsigne(guidage: Guidage) = when {
  guidage.arrive -> virage.enRoute.value?.arrivee?.nom.orEmpty()
  guidage.horsRoute -> getString(if (guidage.rejoindre) R.string.rejoindre else R.string.recalcul)
  else -> texteManoeuvre(guidage.prochaine)
}

fun texteReste(guidage: Guidage) = "${texteDuree(guidage.resteS)} · ${texteDistance(guidage.resteM)}"

fun Context.texteManoeuvre(manoeuvre: Manoeuvre): String {
  val sortie = texteSortie(manoeuvre) ?: return manoeuvre.nom
  return if (manoeuvre.nom.isEmpty()) sortie else "$sortie, ${manoeuvre.nom}"
}

fun Context.texteSortie(manoeuvre: Manoeuvre) = when {
  manoeuvre.sortie > 0 -> getString(R.string.sortie, if (manoeuvre.sortie == 1) "1re" else "${manoeuvre.sortie}e")
  manoeuvre.numero.isNotEmpty() -> getString(R.string.sortie_numero, manoeuvre.numero)
  else -> null
}

fun Context.texteVoies(voies: List<Voie>): String {
  val prises = voies.indices.filter { voies[it].prise != 0 }.joinToString(", ") { "${it + 1}" }
  return getString(R.string.voies, prises, voies.size)
}

fun branches(masque: Int) = BRANCHES.filter { masque and it.bit != 0 }.ifEmpty { BRANCHES.take(1) }

fun voie(voie: Voie): Lane = Lane.Builder().apply {
  branches(voie.directions).forEach { addDirection(LaneDirection.create(it.voiture, it.bit and voie.prise != 0)) }
}.build()

fun Context.dessinerVoies(voies: List<Voie>): Bitmap {
  val cote = (VOIE_DP * resources.displayMetrics.density).roundToInt()
  val dessin = createBitmap(cote * voies.size, cote)
  val pinceau = trait()
  Canvas(dessin).apply {
    scale(cote / COTE_SIGNE, cote / COTE_SIGNE)
    voies.forEach { voie ->
      branches(voie.directions).sortedBy { it.bit and voie.prise }.forEach {
        pinceau.alpha = if (it.bit and voie.prise != 0) 255 else PALE
        dessinerBranche(it.angle, pinceau)
      }
      translate(COTE_SIGNE, 0f)
    }
  }
  return dessin
}

fun Context.image(manoeuvre: Manoeuvre): IconCompat =
  manoeuvre.angle?.let { IconCompat.createWithBitmap(dessinerRond(it)) } ?: IconCompat.createWithResource(this, signe(manoeuvre.type).icone)

private fun trait() = Paint(Paint.ANTI_ALIAS_FLAG).apply {
  color = Color.WHITE
  style = Paint.Style.STROKE
  strokeWidth = 2.4f
  strokeCap = Paint.Cap.ROUND
  strokeJoin = Paint.Join.ROUND
}

private fun Canvas.dessinerBranche(angle: Float, pinceau: Paint) {
  val trait = Path()
  if (angle == DEMI_TOUR) {
    trait.moveTo(16f, 21f)
    trait.lineTo(16f, 9f)
    trait.arcTo(8f, 5f, 16f, 13f, 0f, -180f, false)
    trait.lineTo(8f, 17f)
    trait.moveTo(5f, 14f)
    trait.lineTo(8f, 17f)
    trait.lineTo(11f, 14f)
  } else {
    val sens = Matrix().apply { setRotate(angle, CENTRE, COUDE) }
    trait.moveTo(CENTRE, 5f)
    trait.lineTo(CENTRE, COUDE)
    trait.moveTo(CENTRE - 3f, 8f)
    trait.lineTo(CENTRE, 5f)
    trait.lineTo(CENTRE + 3f, 8f)
    trait.transform(sens)
    trait.moveTo(CENTRE, 21f)
    trait.lineTo(CENTRE, COUDE)
  }
  drawPath(trait, pinceau)
}

private fun Context.dessinerRond(angle: Int): Bitmap {
  val cote = (SIGNE_DP * resources.displayMetrics.density).roundToInt()
  val dessin = createBitmap(cote, cote)
  val pinceau = trait()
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
