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
private const val LARGEUR_MAX_DP = 420
private const val LARGEUR_MIN_DP = 160
private const val COMPTEUR_DP = 140
private const val HAUTEUR_DP = 64
private const val ICONE_DP = 24
private const val BORD_DP = 18
private const val ECART_ICONE_DP = 13

data class PlaceBandeau(val gauche: Int, val bas: Int, val largeurs: IntRange)

fun placeBandeau(gaucheLibre: Int, basLibre: Int, largeurLibre: Int) = if (gaucheLibre >= COLONNE_MIN_DP) {
  val colonne = gaucheLibre - 2 * MARGE_DP
  PlaceBandeau(MARGE_DP, basLibre + MARGE_DP + PANNEAU_ARRIVEE_DP + ECART_DP, colonne..colonne)
} else {
  val max = (largeurLibre - 2 * MARGE_DP - COMPTEUR_DP).coerceIn(LARGEUR_MIN_DP, LARGEUR_MAX_DP)
  PlaceBandeau(gaucheLibre + MARGE_DP, basLibre + MENTIONS_DP + ECART_DP, 0..max)
}

class Bandeau(contexte: Context) : LinearLayout(contexte) {
  private val titre = ligne(24f, 600, R.color.encre_bandeau)
  private val artiste = ligne(18f, 400, R.color.gris_bandeau)

  init {
    gravity = Gravity.CENTER_VERTICAL
    setBackgroundResource(R.drawable.bandeau)
    elevation = VOITURE.habit.relief.dp.toFloat()
    setPadding(BORD_DP.dp, 0, BORD_DP.dp, 0)
    addView(ImageView(contexte).apply { setImageResource(R.drawable.ic_musique) }, LayoutParams(ICONE_DP.dp, ICONE_DP.dp).apply { marginEnd = ECART_ICONE_DP.dp })
    addView(
      LinearLayout(contexte).apply {
        orientation = VERTICAL
        addView(titre)
        addView(artiste)
      },
    )
    isVisible = false
  }

  fun alleger(alerte: Boolean) {
    artiste.isVisible = !alerte && artiste.text.isNotEmpty()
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
    fun enDp(pixels: Int) = (pixels / densite).roundToInt()
    val place = placeBandeau(enDp(libre.left), enDp(hauteur - libre.bottom), enDp(libre.width()))
    minimumWidth = place.largeurs.first.dp
    val texte = (place.largeurs.last - 2 * BORD_DP - ICONE_DP - ECART_ICONE_DP).dp
    titre.maxWidth = texte
    artiste.maxWidth = texte
    updateLayoutParams<FrameLayout.LayoutParams> { height = HAUTEUR_DP.dp }
    translationX = place.gauche.dp.toFloat()
    translationY = -place.bas.dp.toFloat()
  }

  private fun ligne(taille: Float, graisse: Int, couleur: Int) = TextView(context).apply {
    textSize = taille
    typeface = Typeface.create(context.resources.getFont(R.font.instrument), graisse, false)
    setTextColor(context.getColor(couleur))
    maxLines = 1
    includeFontPadding = false
    ellipsize = TextUtils.TruncateAt.END
  }

  private val Int.dp get() = (this * resources.displayMetrics.density).roundToInt()
}
