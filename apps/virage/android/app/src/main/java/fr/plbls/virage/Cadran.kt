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

private const val CADRAN_DP = 68
private const val PANNEAU_DP = 46
private const val DEBORD_DP = 24
private const val HAUSSE_DP = 16
private const val HAUSSE_RADAR_DP = 38
private const val ECART_DP = 4
private const val MARGE_DP = 10

class Cadran(contexte: Context, attributs: AttributeSet? = null) : LinearLayout(contexte, attributs) {
  private val motif = contexte.pilule()
  private val vitesse = rond(600)
  private val limite = rond(700).apply {
    setBackgroundResource(R.drawable.limite)
    setTextColor(context.getColor(R.color.encre_signal))
    isVisible = false
  }
  private val radar = ImageView(contexte).apply {
    setImageBitmap(contexte.pastille(Nature.ZONE_DANGER, PANNEAU_DP.toFloat()))
    contentDescription = contexte.getString(R.string.zone_danger)
    elevation = 7.dp.toFloat()
    isVisible = false
  }

  init {
    orientation = VERTICAL
    clipChildren = false
    addView(motif, LayoutParams(-2, -2).apply { bottomMargin = MARGE_DP.dp / 2 })
    val ronds = FrameLayout(context).apply {
      clipChildren = false
      addView(vitesse, FrameLayout.LayoutParams(CADRAN_DP.dp, CADRAN_DP.dp, Gravity.BOTTOM or Gravity.LEFT))
      addView(limite, FrameLayout.LayoutParams(PANNEAU_DP.dp, PANNEAU_DP.dp, Gravity.BOTTOM or Gravity.LEFT))
      addView(radar, FrameLayout.LayoutParams(PANNEAU_DP.dp, PANNEAU_DP.dp, Gravity.BOTTOM or Gravity.LEFT))
    }
    addView(ronds, LayoutParams(-2, -2))
    vitesse.setLineSpacing(0f, 0.85f)
    limiter(null)
  }

  fun montrer(position: Location, etat: Vitesse?) {
    limiter(etat)
    vitesse.calibrer(26f, kmh(position))
    vitesse.text = SpannableStringBuilder("${if (position.estimee) "–" else kmh(position)}\n")
      .append(context.getString(R.string.kmh), AbsoluteSizeSpan(13, true), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
  }

  fun limiter(recu: Vitesse?) {
    val reglages = context.virage.reglages
    val etat = recu.takeIf { reglages[Reglage.LIMITATION] }
    vitesse.isVisible = reglages[Reglage.VITESSE]
    limite.isVisible = etat?.limite != null
    radar.isVisible = context.virage.proche.value?.run { zone && signalee } == true
    if (vitesse.isVisible) {
      limite.placer(CADRAN_DP + DEBORD_DP - PANNEAU_DP, CADRAN_DP + HAUSSE_DP - PANNEAU_DP)
      radar.placer(0, CADRAN_DP + HAUSSE_RADAR_DP - PANNEAU_DP)
    } else {
      limite.placer(0, 0)
      radar.placer(if (limite.isVisible) PANNEAU_DP + ECART_DP else 0, 0)
    }
    val exces = etat?.exces == true
    vitesse.setBackgroundResource(if (exces) R.drawable.cadran_exces else R.drawable.cadran)
    vitesse.setTextColor(context.getColor(if (exces) R.color.encre_inverse else R.color.encre))
    limite.text = etat?.limite?.toString()
    limite.calibrer(19f, etat?.limite ?: 0)
    limite.contentDescription = etat?.limite?.let { context.getString(R.string.limite, it) }
    val perdu = context.virage.gpsPerdu.value
    motif.isVisible = perdu || etat?.motif != null
    motif.backgroundTintList = context.getColorStateList(R.color.encre)
    motif.setTextColor(context.getColor(R.color.encre_inverse))
    (if (perdu) R.string.gps_perdu else etat?.motif?.titre)?.let(motif::setText)
  }

  private fun View.placer(gauche: Int, bas: Int) {
    val (x, y) = gauche.dp to bas.dp
    val place = layoutParams as FrameLayout.LayoutParams
    if (place.leftMargin != x || place.bottomMargin != y) updateLayoutParams<FrameLayout.LayoutParams> {
      leftMargin = x
      bottomMargin = y
    }
  }

  private fun TextView.calibrer(taille: Float, nombre: Int) =
    setTextSize(TypedValue.COMPLEX_UNIT_DIP, if (nombre > 99) taille * 0.9f else taille)

  private fun rond(graisse: Int) = TextView(context).apply {
    typeface = Typeface.create(context.resources.getFont(R.font.bricolage), graisse, false)
    gravity = Gravity.CENTER
    elevation = 6.dp.toFloat()
  }

  private val Int.dp get() = (this * context.resources.displayMetrics.density).roundToInt()
}

fun Context.pilule() = TextView(this).apply {
  val marge = (MARGE_DP * resources.displayMetrics.density).roundToInt()
  setBackgroundResource(R.drawable.pilule)
  textSize = 14f
  setPadding(marge, marge / 2, marge, marge / 2)
  isVisible = false
}

fun kmh(position: Location) = (position.speed * 3.6).roundToInt()
