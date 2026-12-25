package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import androidx.car.app.navigation.model.Lane
import androidx.car.app.navigation.model.LaneDirection
import androidx.car.app.navigation.model.Maneuver
import androidx.core.graphics.createBitmap
import androidx.core.graphics.drawable.IconCompat
import androidx.core.graphics.drawable.toBitmap
import androidx.core.graphics.withRotation
import androidx.core.graphics.withTranslation
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

private const val PALE = 77
private const val SIGNE_DP = 72
private const val COTE_ROND = 50f
private const val RAYON = 11.5f
private const val PIED_ROND = 17f
private const val COU = 16f
private const val POINTE = 11.5f
private const val DEBORD = 1.5f
private const val CHIFFRE = 14.5f
private const val ECART_BRANCHES = 60

private const val VOIE_DP = 44
private const val COTE_VOIE = 40f
private const val LARGEUR_VOIE = 36f
private const val PIED_VOIE = 37f
private const val TRAIT_VOIE = 4.8f
private const val PALE_SEPARATION = 51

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
  Branche(256, -180f, LaneDirection.SHAPE_U_TURN_LEFT),
)

enum class Nature(val icone: Int, val fond: Int = R.color.signal, val encre: Int = R.color.encre_signal) {
  ZONE_DANGER(R.drawable.ic_gendarme, R.color.zone, R.color.encre_zone),
  ACCIDENT(R.drawable.ic_accident),
  BOUCHON(R.drawable.ic_bouchon),
  TRAVAUX(R.drawable.ic_travaux),
  OBSTACLE(R.drawable.ic_obstacle),
  VEHICULE(R.drawable.ic_vehicule),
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
  18 -> Signe(R.drawable.ic_sortie_droite, Maneuver.TYPE_ON_RAMP_SLIGHT_RIGHT)
  19 -> Signe(R.drawable.ic_sortie_gauche, Maneuver.TYPE_ON_RAMP_SLIGHT_LEFT)
  20 -> Signe(R.drawable.ic_sortie_droite, Maneuver.TYPE_OFF_RAMP_SLIGHT_RIGHT)
  21 -> Signe(R.drawable.ic_sortie_gauche, Maneuver.TYPE_OFF_RAMP_SLIGHT_LEFT)
  23 -> Signe(R.drawable.ic_rester_droite, Maneuver.TYPE_KEEP_RIGHT)
  24 -> Signe(R.drawable.ic_rester_gauche, Maneuver.TYPE_KEEP_LEFT)
  25 -> Signe(R.drawable.ic_rejoindre_gauche, Maneuver.TYPE_MERGE_SIDE_UNSPECIFIED)
  26 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_ENTER_CCW)
  27 -> Signe(R.drawable.ic_rond_point, Maneuver.TYPE_ROUNDABOUT_EXIT_CCW)
  28 -> Signe(R.drawable.ic_tout_droit, Maneuver.TYPE_FERRY_BOAT)
  37 -> Signe(R.drawable.ic_rejoindre_droite, Maneuver.TYPE_MERGE_RIGHT)
  38 -> Signe(R.drawable.ic_rejoindre_gauche, Maneuver.TYPE_MERGE_LEFT)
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
  val separation = trait(1.4f).apply {
    alpha = PALE_SEPARATION
    strokeCap = Paint.Cap.BUTT
    pathEffect = DashPathEffect(floatArrayOf(3f, 3f), 0f)
  }
  Canvas(dessin).apply {
    scale(cote / COTE_VOIE, cote / COTE_VOIE)
    voies.forEachIndexed { rang, voie ->
      if (rang > 0) drawLine(0f, 5f, 0f, PIED_VOIE, separation)
      dessinerVoie(voie)
      translate(COTE_VOIE, 0f)
    }
  }
  return dessin
}

fun Drawable.retrait(cote: Int): Int {
  val points = IntArray(cote * cote)
  toBitmap(cote, cote).getPixels(points, 0, cote, 0, 0, cote, cote)
  return (0 until cote).firstOrNull { x -> (0 until cote).any { y -> points[y * cote + x] != 0 } } ?: 0
}

fun Context.image(manoeuvre: Manoeuvre): IconCompat =
  manoeuvre.angle?.let { IconCompat.createWithBitmap(dessinerRond(it, manoeuvre.sortie)) } ?: IconCompat.createWithResource(this, signe(manoeuvre.type).icone)

private fun trait(epaisseur: Float) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
  color = Color.WHITE
  style = Paint.Style.STROKE
  strokeWidth = epaisseur
  strokeCap = Paint.Cap.ROUND
  strokeJoin = Paint.Join.ROUND
}

private fun plein(contour: Float) = trait(contour).apply { style = Paint.Style.FILL_AND_STROKE }

private fun tete(longueur: Float, largeur: Float) = Path().apply {
  moveTo(0f, -longueur)
  lineTo(largeur / 2, 0f)
  lineTo(-largeur / 2, 0f)
  close()
}

private class Courbe(val coude: Float, val rayon: Float, val longueur: Float)

private fun courbe(angle: Float, seule: Boolean, voisins: List<Float>) = when (abs(angle)) {
  0f -> Courbe(20f, 0f, 7f)
  45f -> when {
    seule -> Courbe(25f, 7.5f, 10f)
    90f in voisins -> Courbe(27f, 6f, 12f)
    else -> Courbe(35f, 6f, 19.7f)
  }
  90f -> when {
    seule -> Courbe(23.5f, 7.5f, 2.5f)
    voisins.any { it > 90 } -> Courbe(19f, 7.5f, 3.6f)
    45f in voisins -> Courbe(35f, 7.5f, 3.6f)
    else -> Courbe(32f, 7.5f, 3.6f)
  }
  135f -> when {
    seule -> Courbe(16f, 5.5f, 3f)
    90f in voisins -> Courbe(29f, 5f, 3f)
    else -> Courbe(23f, 5f, 3f)
  }
  else -> when {
    seule -> Courbe(13.5f, 8f, 6.5f)
    90f in voisins -> Courbe(29f, 6f, 0f)
    else -> Courbe(26f, 8f, 1f)
  }
}

private fun Canvas.dessinerVoie(voie: Voie) {
  val branches = branches(voie.directions)
  val seule = branches.size == 1
  val pointe = if (seule) tete(9f, 14.5f) else tete(8.4f, 12.6f)
  val place = RectF()
  val formes = branches.map { branche ->
    val voisins = branches.filter { it.angle * branche.angle > 0 }.map { abs(it.angle) }
    val tige = Path()
    val tete = Path()
    courbe(branche.angle, seule, voisins).run {
      val tour = Math.toRadians(branche.angle.toDouble())
      val sens = if (branche.angle < 0) -1 else 1
      val x = sens * rayon * (1 - cos(tour).toFloat()) + longueur * sin(tour).toFloat()
      val y = coude - sens * rayon * sin(tour).toFloat() - longueur * cos(tour).toFloat()
      tige.moveTo(0f, PIED_VOIE)
      tige.lineTo(0f, coude)
      if (rayon > 0) tige.arcTo(min(0f, 2 * sens * rayon), coude - rayon, max(0f, 2 * sens * rayon), coude + rayon, if (sens > 0) 180f else 0f, branche.angle, false)
      tige.lineTo(x, y)
      tete.addPath(pointe, Matrix().apply { setRotate(branche.angle); postTranslate(x, y) })
    }
    listOf(tige, tete).forEach { place.union(RectF().apply { it.computeBounds(this, true) }) }
    Triple(branche.bit and voie.prise != 0, tige, tete)
  }
  withTranslation(COTE_VOIE / 2, PIED_VOIE) {
    val echelle = min(1f, LARGEUR_VOIE / (place.width() + TRAIT_VOIE))
    scale(echelle, echelle)
    translate(-place.centerX(), -PIED_VOIE)
    listOf(false, true).forEach { prise ->
      saveLayerAlpha(null, if (prise) 255 else PALE)
      formes.filter { it.first == prise }.forEach { (_, tige, tete) ->
        drawPath(tige, trait(TRAIT_VOIE))
        drawPath(tete, plein(2.4f))
      }
      restore()
    }
  }
}

private fun Context.dessinerRond(angle: Int, sortie: Int): Bitmap {
  val cote = (SIGNE_DP * resources.displayMetrics.density).roundToInt()
  val dessin = createBitmap(cote, cote)
  val tourne = angle.coerceIn(ECART_BRANCHES, 360 - ECART_BRANCHES).toFloat()
  val tour = Math.toRadians(tourne.toDouble())
  val x = (COU + POINTE) * sin(tour).toFloat()
  val y = (COU + POINTE) * cos(tour).toFloat()
  val pinceau = trait(7f)
  val place = RectF(-RAYON, -RAYON, RAYON, RAYON).apply {
    inset(-pinceau.strokeWidth / 2, -pinceau.strokeWidth / 2)
    union(0f, PIED_ROND + pinceau.strokeWidth / 2)
    union(x - DEBORD, y - DEBORD, x + DEBORD, y + DEBORD)
  }
  Canvas(dessin).apply {
    scale(cote / COTE_ROND, cote / COTE_ROND)
    translate(COTE_ROND / 2 - place.centerX(), COTE_ROND / 2 - place.centerY())
    drawCircle(0f, 0f, RAYON, trait(5.6f).apply { alpha = PALE })
    drawArc(-RAYON, -RAYON, RAYON, RAYON, 90f, -tourne, false, pinceau)
    drawLine(0f, RAYON, 0f, PIED_ROND, pinceau)
    withRotation(180 - tourne) {
      drawLine(0f, -RAYON, 0f, -COU, pinceau)
      translate(0f, -COU)
      drawPath(tete(POINTE, 19f), plein(2 * DEBORD))
    }
    val chiffre = Paint(Paint.ANTI_ALIAS_FLAG).apply {
      color = Color.WHITE
      typeface = Typeface.create(resources.getFont(R.font.bricolage), 700, false)
      textAlign = Paint.Align.CENTER
      textSize = CHIFFRE
    }
    val texte = "$sortie"
    val hauteur = Rect().apply { chiffre.getTextBounds(texte, 0, texte.length, this) }
    drawText(texte, 0f, -hauteur.exactCenterY(), chiffre)
  }
  return dessin
}

fun Context.texteProche(proche: Proche) = when {
  !proche.dedans -> texteDistance(proche.distanceM)
  proche.resteM > 0 -> getString(R.string.encore, texteDistance(proche.resteM))
  else -> ""
}
