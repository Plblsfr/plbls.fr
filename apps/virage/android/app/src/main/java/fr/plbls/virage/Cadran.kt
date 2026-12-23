package fr.plbls.virage

import android.content.Context
import android.location.Location
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import kotlin.math.roundToInt

private const val TAILLE_DP = 52

class Cadran(contexte: Context) : LinearLayout(contexte) {
  private val vitesse = rond(R.drawable.rond, R.color.encre_inverse)
  private val limite = rond(R.drawable.limite, R.color.encre_signal)

  fun montrer(position: Location, guidage: Guidage?) {
    isVisible = guidage != null
    vitesse.text = kmh(position).toString()
    vitesse.backgroundTintList = context.getColorStateList(if (guidage?.exces == true) R.color.danger else R.color.encre)
    limite.isVisible = guidage?.limite != null
    limite.text = guidage?.limite?.toString()
  }

  private fun rond(fond: Int, couleur: Int) = TextView(context).apply {
    setBackgroundResource(fond)
    setTextColor(context.getColor(couleur))
    textSize = 20f
    typeface = context.resources.getFont(R.font.bricolage)
    gravity = Gravity.CENTER
    val taille = (TAILLE_DP * context.resources.displayMetrics.density).toInt()
    this@Cadran.addView(this, LayoutParams(taille, taille).apply { marginEnd = taille / 8 })
  }
}

fun kmh(position: Location) = (position.speed * 3.6).roundToInt()
