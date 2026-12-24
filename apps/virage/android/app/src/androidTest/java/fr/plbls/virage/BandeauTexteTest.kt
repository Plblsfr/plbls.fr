package fr.plbls.virage

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Rect
import android.view.Gravity
import android.view.View.MeasureSpec
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.view.descendants
import androidx.core.view.isVisible
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BandeauTexteTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val contexte = instrumentation.targetContext
  private val densite = contexte.resources.displayMetrics.density

  @Test
  fun leTitreEtLArtisteTiennentEnEntier() {
    val court = dessiner("court", Musique("L'enfant et la mer", "Scylla et Sofiane Pamart"))
    assertEquals(listOf(0, 0), court.coupes)
    val seul = dessiner("seul", Musique("Veridis Quo", ""))
    assertEquals(0, seul.coupes.first())
    assertTrue(seul.largeur < court.largeur)
  }

  @Test
  fun unTitreTresLongEstCoupeSansToucherLeCompteur() {
    val long = dessiner("long", Musique("Concerto pour piano et orchestre numéro 21 en do majeur", "Orchestre philharmonique de Berlin"))
    assertTrue(long.largeur <= (421 * densite).toInt())
    assertTrue(long.coupes.first() > 0)
    assertEquals(0, long.coupes.last())
  }

  @Test
  fun laColonneDesPanneauxEstRemplie() {
    val colonne = dessiner("colonne", Musique("L'enfant et la mer", "Scylla et Sofiane Pamart"), 344)
    assertEquals(320 * densite, colonne.largeur.toFloat(), 2f)
    assertEquals(listOf(0, 0), colonne.coupes)
  }

  private class Rendu(val largeur: Int, val coupes: List<Int>)

  private fun dessiner(nom: String, musique: Musique, gauche: Int = 0): Rendu {
    lateinit var rendu: Rendu
    instrumentation.runOnMainSync {
      val largeur = (730 * densite).toInt()
      val hauteur = (400 * densite).toInt()
      val bandeau = Bandeau(contexte)
      val cadre = FrameLayout(contexte).apply {
        setBackgroundColor(Color.LTGRAY)
        addView(bandeau, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.START))
      }
      bandeau.placer(Rect((gauche * densite).toInt(), 0, largeur, hauteur), hauteur)
      bandeau.montrer(musique)
      cadre.measure(MeasureSpec.makeMeasureSpec(largeur, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(hauteur, MeasureSpec.EXACTLY))
      cadre.layout(0, 0, largeur, hauteur)
      val image = Bitmap.createBitmap(largeur, hauteur, Bitmap.Config.ARGB_8888)
      cadre.draw(Canvas(image))
      File(contexte.getExternalFilesDir(null), "bandeau-$nom.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
      rendu = Rendu(bandeau.width, bandeau.descendants.filterIsInstance<TextView>().filter { it.isVisible }.map { it.layout.getEllipsisCount(0) }.toList())
    }
    return rendu
  }
}
