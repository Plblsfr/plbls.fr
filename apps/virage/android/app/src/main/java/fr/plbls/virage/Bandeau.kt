package fr.plbls.virage

import android.content.Context
import android.graphics.Rect
import android.graphics.Typeface
import android.text.TextUtils
import android.view.Gravity
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.core.view.updateLayoutParams
import kotlin.math.roundToInt

private const val MARGE_DP = 12
private const val ECART_DP = 8
private const val PANNEAU_ARRIVEE_DP = 84
private const val MENTIONS_DP = 24
private const val COLONNE_MIN_DP = 160
private const val LARGEUR_LIBRE_DP = 240
private const val HAUTEUR_DP = 34
private const val ICONE_DP = 16
private const val PART_ARTISTE = 0.4

data class PlaceBandeau(val gauche: Int, val bas: Int, val largeur: Int)

fun placeBandeau(gaucheLibre: Int, basLibre: Int) = if (gaucheLibre >= COLONNE_MIN_DP) {
  PlaceBandeau(MARGE_DP, basLibre + MARGE_DP + PANNEAU_ARRIVEE_DP + ECART_DP, gaucheLibre - 2 * MARGE_DP)
} else {
  PlaceBandeau(gaucheLibre + MARGE_DP, basLibre + MENTIONS_DP + ECART_DP, LARGEUR_LIBRE_DP)
}

class Bandeau(contexte: Context) : LinearLayout(contexte) {
  private val titre = ligne(14f, 600, R.color.encre_bandeau)
  private val artiste = ligne(12.5f, 400, R.color.gris_bandeau)

  init {
    gravity = Gravity.CENTER_VERTICAL
    setBackgroundResource(R.drawable.bandeau)
    setPadding(15.dp, 0, 15.dp, 0)
    addView(ImageView(contexte).apply { setImageResource(R.drawable.ic_musique) }, LayoutParams(ICONE_DP.dp, ICONE_DP.dp).apply { marginEnd = 9.dp })
    addView(titre, LayoutParams(0, -2, 1f))
    addView(artiste, LayoutParams(-2, -2).apply { marginStart = 12.dp })
    isVisible = false
  }

  fun montrer(musique: Musique?) {
    isVisible = musique != null
    if (musique == null) return
    titre.text = musique.titre
    artiste.text = musique.artiste
    artiste.isVisible = musique.artiste.isNotEmpty()
  }

  fun placer(libre: Rect, hauteur: Int) {
    val densite = resources.displayMetrics.density
    val place = placeBandeau((libre.left / densite).roundToInt(), ((hauteur - libre.bottom) / densite).roundToInt())
    updateLayoutParams<FrameLayout.LayoutParams> {
      width = place.largeur.dp
      height = HAUTEUR_DP.dp
    }
    artiste.maxWidth = (place.largeur.dp * PART_ARTISTE).roundToInt()
    translationX = place.gauche.dp.toFloat()
    translationY = -place.bas.dp.toFloat()
  }

  private fun ligne(taille: Float, graisse: Int, couleur: Int) = TextView(context).apply {
    textSize = taille
    typeface = Typeface.create(context.resources.getFont(R.font.instrument), graisse, false)
    setTextColor(context.getColor(couleur))
    maxLines = 1
    ellipsize = TextUtils.TruncateAt.END
  }

  private val Int.dp get() = (this * resources.displayMetrics.density).roundToInt()
}
