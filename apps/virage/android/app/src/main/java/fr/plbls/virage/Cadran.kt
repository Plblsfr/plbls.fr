package fr.plbls.virage

import android.content.Context
import android.location.Location
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import kotlin.math.roundToInt

private const val TAILLE_DP = 52
private const val MARGE_DP = 10

class Cadran(contexte: Context) : LinearLayout(contexte) {
  private val vitesse = rond(R.drawable.rond, R.color.encre_inverse)
  private val limite = rond(R.drawable.limite, R.color.encre_signal)

  private val motif = TextView(context).apply {
    setBackgroundResource(R.drawable.pilule)
    backgroundTintList = context.getColorStateList(R.color.encre)
    setTextColor(context.getColor(R.color.encre_inverse))
    textSize = 14f
    val marge = (MARGE_DP * context.resources.displayMetrics.density).toInt()
    setPadding(marge, marge / 2, marge, marge / 2)
    this@Cadran.addView(this)
  }

  init {
    gravity = Gravity.CENTER_VERTICAL
  }

  fun montrer(position: Location, etat: Vitesse?) {
    vitesse.text = kmh(position).toString()
    vitesse.backgroundTintList = context.getColorStateList(if (etat?.exces == true) R.color.danger else R.color.encre)
    limite.isVisible = etat?.limite != null
    limite.text = etat?.limite?.toString()
    motif.isVisible = etat?.motif != null
    etat?.motif?.let { motif.setText(it.titre) }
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
