package fr.plbls.virage

import android.content.Context
import android.graphics.Typeface
import android.location.Location
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.AbsoluteSizeSpan
import android.util.AttributeSet
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import kotlin.math.roundToInt

private const val ECART_DP = 4
private const val PART_MARGE = 0.7f

class Tailles(
  val rond: Int, val panneau: Int, val debord: Int, val hausse: Int, val hausseRadar: Int, val vitesse: Float, val vitesseLongue: Float,
  val limite: Float, val limiteLongue: Float, val etiquette: Float, val rue: Float, val lignesRue: Int, val largeurRue: Int, val cotesRue: Int, val hausseRue: Int,
)

val TELEPHONE = Tailles(
  rond = 68, panneau = 46, debord = 24, hausse = 16, hausseRadar = 38, vitesse = 26f, vitesseLongue = 23f, limite = 19f, limiteLongue = 17f,
  etiquette = 14f, rue = 18f, lignesRue = 1, largeurRue = 120, cotesRue = 108, hausseRue = 28,
)
val VOITURE = Tailles(
  rond = 84, panneau = 60, debord = 38, hausse = 17, hausseRadar = 51, vitesse = 32f, vitesseLongue = 28f, limite = 24f, limiteLongue = 24f,
  etiquette = 24f, rue = 24f, lignesRue = 2, largeurRue = 176, cotesRue = 138, hausseRue = 8,
)

class Cadran @JvmOverloads constructor(contexte: Context, attributs: AttributeSet? = null, private val tailles: Tailles = TELEPHONE) :
  LinearLayout(contexte, attributs) {
  var direGpsPerdu = true
  private val motif = contexte.pilule(tailles.etiquette)
  private val vitesse = rond(600)
  private val limite = rond(700).apply {
    setBackgroundResource(R.drawable.limite)
    setTextColor(context.getColor(R.color.encre_signal))
    isVisible = false
  }
  private val radar = ImageView(contexte).apply {
    setImageBitmap(contexte.pastille(Nature.ZONE_DANGER, tailles.panneau.toFloat()))
    contentDescription = contexte.getString(R.string.zone_danger)
    accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    elevation = 7.dp.toFloat()
    isVisible = false
  }

  init {
    orientation = VERTICAL
    clipChildren = false
    addView(motif, LayoutParams(-2, -2).apply { bottomMargin = ECART_DP.dp })
    val ronds = FrameLayout(context).apply {
      clipChildren = false
      listOf(vitesse to tailles.rond, limite to tailles.panneau, radar to tailles.panneau).forEach { (vue, dp) ->
        addView(vue, FrameLayout.LayoutParams(dp.dp, dp.dp, Gravity.BOTTOM or Gravity.LEFT))
      }
    }
    addView(ronds, LayoutParams(-2, -2))
    vitesse.setLineSpacing(0f, 0.85f)
    limiter(null)
  }

  fun montrer(position: Location, etat: Vitesse?) {
    limiter(etat)
    vitesse.calibrer(kmh(position), tailles.vitesse, tailles.vitesseLongue)
    vitesse.text = SpannableStringBuilder("${if (position.estimee) "–" else kmh(position)}\n")
      .append(context.getString(R.string.kmh), AbsoluteSizeSpan((tailles.vitesse / 2).roundToInt(), true), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
  }

  fun limiter(recu: Vitesse?) {
    val reglages = context.virage.reglages
    val etat = recu.takeIf { reglages[Reglage.LIMITATION] }
    vitesse.isVisible = reglages[Reglage.VITESSE]
    limite.isVisible = etat?.limite != null
    val zone = context.virage.proche.value?.takeIf { it.zone && it.signalee }
    radar.isVisible = zone != null
    zone?.let { radar.annoncer(it.alerte.id, context.getString(R.string.zone_danger)) }
    if (vitesse.isVisible) {
      limite.placer(tailles.run { rond + debord - panneau }, tailles.run { rond + hausse - panneau })
      radar.placer(0, tailles.run { rond + hausseRadar - panneau })
    } else {
      limite.placer(0, 0)
      radar.placer(if (limite.isVisible) tailles.panneau + ECART_DP else 0, 0)
    }
    val exces = etat?.exces == true
    vitesse.setBackgroundResource(if (exces) R.drawable.cadran_exces else R.drawable.cadran)
    vitesse.setTextColor(context.getColor(if (exces) R.color.encre_exces else R.color.encre))
    limite.text = etat?.limite?.toString()
    limite.calibrer(etat?.limite ?: 0, tailles.limite, tailles.limiteLongue)
    limite.contentDescription = etat?.limite?.let { context.getString(R.string.limite, it) }
    val texte = context.virage.run {
      getString(R.string.gps_perdu).takeIf { direGpsPerdu && gpsPerdu.value } ?: alertesPerdues() ?: etat?.motif?.let { getString(it.titre) } ?: alertesReduites()
    }
    motif.isVisible = texte != null
    motif.text = texte
    motif.backgroundTintList = context.getColorStateList(R.color.encre)
    motif.setTextColor(context.getColor(R.color.encre_inverse))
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

  private fun rond(graisse: Int) = TextView(context).apply {
    typeface = Typeface.create(context.resources.getFont(R.font.bricolage), graisse, false)
    gravity = Gravity.CENTER
    elevation = 6.dp.toFloat()
  }

  private val Int.dp get() = (this * context.resources.displayMetrics.density).roundToInt()
}

fun Context.pilule(taille: Float) = TextView(this).apply {
  val marge = (PART_MARGE * taille * resources.displayMetrics.density).roundToInt()
  setBackgroundResource(R.drawable.pilule)
  textSize = taille
  setPadding(marge, marge / 2, marge, marge / 2)
  isVisible = false
}

fun kmh(position: Location) = (position.speed * 3.6).roundToInt()
