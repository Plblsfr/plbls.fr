package fr.plbls.virage

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Path
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.graphics.drawable.DrawableWrapper
import android.graphics.drawable.LayerDrawable
import android.location.Location
import android.util.AttributeSet
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.graphics.ColorUtils
import androidx.core.graphics.withSave
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import kotlin.math.roundToInt

private const val ECART_DP = 4
private const val AIR_DP = 3
private const val PIED_VITESSE = 0.1f
private const val SERRE_UNITE = 0.22f
private const val PART_MARGE = 0.7f

class Habit(
  val etiquette: Int, val fond: Int, val encre: Int, val cadran: Int, val vitesse: Int, val unite: Int, val graisse: Int, val relief: Int,
)

class Tailles(
  val rond: Int, val panneau: Int, val debord: Int, val hausse: Int, val hausseRadar: Int, val vitesse: Float, val vitesseLongue: Float,
  val unite: Float, val limite: Float, val limiteLongue: Float, val etiquette: Float, val rue: Float, val lignesRue: Int, val largeurRue: Int, val cotesRue: Int, val hausseRue: Int,
  val habit: Habit,
)

val TELEPHONE = Tailles(
  rond = 68, panneau = 46, debord = 24, hausse = 16, hausseRadar = 38, vitesse = 28f, vitesseLongue = 23f, unite = 13f, limite = 20f, limiteLongue = 16.5f,
  etiquette = 15f, rue = 17f, lignesRue = 1, largeurRue = 120, cotesRue = 108, hausseRue = 28,
  habit = Habit(
    etiquette = R.drawable.etiquette, fond = R.color.encre, encre = R.color.encre_inverse, cadran = R.drawable.cadran, vitesse = R.color.encre, unite = R.color.gris,
    graisse = 400, relief = 0,
  ),
)
val VOITURE = Tailles(
  rond = 84, panneau = 60, debord = 38, hausse = 17, hausseRadar = 51, vitesse = 32f, vitesseLongue = 28f, unite = 16f, limite = 24f, limiteLongue = 24f,
  etiquette = 24f, rue = 24f, lignesRue = 2, largeurRue = 176, cotesRue = 138, hausseRue = 8,
  habit = Habit(
    etiquette = R.drawable.bandeau, fond = R.color.bandeau, encre = R.color.encre_bandeau, cadran = R.drawable.cadran_voiture, vitesse = R.color.encre_bandeau,
    unite = R.color.gris_bandeau, graisse = 600, relief = 6,
  ),
)

private class Mordu(cadran: Drawable, private val morsure: Path) : DrawableWrapper(cadran) {
  override fun draw(toile: Canvas) = toile.withSave {
    clipOutPath(morsure)
    super.draw(this)
  }
}

class Cadran @JvmOverloads constructor(contexte: Context, attributs: AttributeSet? = null, private val tailles: Tailles = TELEPHONE) :
  LinearLayout(contexte, attributs) {
  var direGpsPerdu = true
  private val motif = contexte.pilule(tailles)
  private val vitesse = chiffres(600).apply { fontFeatureSettings = "tnum" }
  private val unite = TextView(contexte).apply {
    typeface = Typeface.create(contexte.resources.getFont(R.font.instrument), 500, false)
    includeFontPadding = false
    setTextSize(TypedValue.COMPLEX_UNIT_DIP, tailles.unite)
    setText(R.string.kmh)
  }
  private val rond = LinearLayout(contexte).apply {
    orientation = VERTICAL
    elevation = 6.dp.toFloat()
    isScreenReaderFocusable = true
    setPadding(0, 0, 0, (PIED_VITESSE * tailles.rond.dp).roundToInt())
    addView(vitesse)
    addView(unite, LayoutParams(-2, -2).apply { topMargin = -(SERRE_UNITE * tailles.vitesse.roundToInt().dp).roundToInt() })
  }
  private val fonds = LayerDrawable(arrayOf(contexte.getDrawable(tailles.habit.cadran), contexte.getDrawable(R.drawable.cadran_exces)))
  private var mordus: List<View>? = null
  private var rouge = false
  private var fondu: ValueAnimator? = null
  private val limite = chiffres(700).apply {
    elevation = 6.dp.toFloat()
    setBackgroundResource(R.drawable.limite)
    setTextColor(context.getColor(R.color.encre_signal))
    isVisible = false
  }
  private val radar = ImageView(contexte).apply {
    setImageBitmap(contexte.pastille(Nature.ZONE_DANGER, tailles.panneau.toFloat()))
    contentDescription = contexte.getString(R.string.zone_danger)
    accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    elevation = 6.dp.toFloat()
    isVisible = false
  }

  init {
    orientation = VERTICAL
    clipChildren = false
    addView(motif, LayoutParams(-2, -2).apply { bottomMargin = ECART_DP.dp })
    val ronds = FrameLayout(context).apply {
      clipChildren = false
      listOf(rond to tailles.rond, limite to tailles.panneau, radar to tailles.panneau).forEach { (vue, dp) ->
        addView(vue, FrameLayout.LayoutParams(dp.dp, dp.dp, Gravity.BOTTOM or Gravity.LEFT))
      }
    }
    addView(ronds, LayoutParams(-2, -2))
    rougir(0f)
    limiter(null)
  }

  fun montrer(position: Location, etat: Vitesse?) {
    limiter(etat)
    vitesse.calibrer(kmh(position), tailles.vitesse, tailles.vitesseLongue)
    vitesse.text = if (position.estimee) "–" else "${kmh(position)}"
  }

  fun limiter(recu: Vitesse?) {
    val reglages = context.virage.reglages
    val etat = recu.takeIf { reglages[Reglage.LIMITATION] }
    rond.isVisible = reglages[Reglage.VITESSE]
    limite.isVisible = etat?.limite != null
    val zone = context.virage.proche.value?.takeIf { it.zone && it.signalee }
    radar.isVisible = zone != null
    zone?.let { radar.annoncer(it.alerte.id, context.getString(R.string.zone_danger)) }
    if (rond.isVisible) {
      limite.placer(tailles.run { rond + debord - panneau }, tailles.run { rond + hausse - panneau })
      radar.placer(0, tailles.run { rond + hausseRadar - panneau })
    } else {
      limite.placer(0, 0)
      radar.placer(if (limite.isVisible) tailles.panneau + ECART_DP else 0, 0)
    }
    mordre()
    colorer(etat?.exces == true)
    limite.text = etat?.limite?.toString()
    limite.calibrer(etat?.limite ?: 0, tailles.limite, tailles.limiteLongue)
    limite.contentDescription = etat?.limite?.let { context.getString(R.string.limite, it) }
    val texte = context.virage.run {
      getString(R.string.gps_perdu).takeIf { direGpsPerdu && gpsPerdu.value } ?: alertesPerdues() ?: etat?.motif?.let { getString(it.titre) } ?: alertesReduites()
    }
    motif.isVisible = texte != null
    motif.text = texte
  }

  private fun colorer(exces: Boolean) {
    if (exces == rouge) return
    rouge = exces
    fondu?.cancel()
    fondu = animer(COULEUR_MS, POSER) { rougir(if (exces) it else 1 - it) }
  }

  private fun rougir(part: Float) {
    fonds.getDrawable(1).alpha = (part * OPAQUE).roundToInt()
    listOf(vitesse to tailles.habit.vitesse, unite to tailles.habit.unite).forEach { (texte, encre) ->
      texte.setTextColor(ColorUtils.blendARGB(context.getColor(encre), context.getColor(R.color.encre_rouge), part))
    }
  }

  private fun mordre() {
    val panneaux = listOf(limite, radar).filter { it.isVisible }
    if (panneaux == mordus) return
    mordus = panneaux
    rond.gravity = Gravity.CENTER_HORIZONTAL or if (panneaux.isEmpty()) Gravity.CENTER_VERTICAL else Gravity.BOTTOM
    val morsure = Path()
    panneaux.map { it.layoutParams as FrameLayout.LayoutParams }.forEach {
      val rayon = it.width / 2f
      morsure.addCircle(it.leftMargin + rayon, tailles.rond.dp - it.bottomMargin - rayon, rayon + AIR_DP.dp, Path.Direction.CW)
    }
    rond.background = Mordu(fonds, morsure)
  }

  private fun View.placer(gauche: Int, bas: Int) {
    val (x, y) = gauche.dp to bas.dp
    val place = layoutParams as FrameLayout.LayoutParams
    if (place.leftMargin != x || place.bottomMargin != y) updateLayoutParams<FrameLayout.LayoutParams> {
      leftMargin = x
      bottomMargin = y
    }
  }

  private fun TextView.calibrer(nombre: Int, taille: Float, longue: Float) =
    setTextSize(TypedValue.COMPLEX_UNIT_DIP, if (nombre > 99) longue else taille)

  private fun chiffres(graisse: Int) = TextView(context).apply {
    typeface = Typeface.create(context.resources.getFont(R.font.bricolage), graisse, false)
    includeFontPadding = false
    gravity = Gravity.CENTER
  }

  private val Int.dp get() = (this * context.resources.displayMetrics.density).roundToInt()
}

fun Context.pilule(tailles: Tailles) = TextView(this).apply {
  val marge = (PART_MARGE * tailles.etiquette * resources.displayMetrics.density).roundToInt()
  textSize = tailles.etiquette
  setPadding(marge, marge / 2, marge, marge / 2)
  habiller(tailles.habit)
  typeface = Typeface.create(context.resources.getFont(R.font.instrument), tailles.habit.graisse, false)
  isVisible = false
}

fun TextView.habiller(habit: Habit) {
  setBackgroundResource(habit.etiquette)
  setTextColor(context.getColor(habit.encre))
  elevation = habit.relief * resources.displayMetrics.density
}

fun kmh(position: Location) = (position.speed * 3.6).roundToInt()
