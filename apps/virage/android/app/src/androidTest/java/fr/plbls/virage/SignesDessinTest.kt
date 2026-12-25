package fr.plbls.virage

import android.graphics.Bitmap
import android.graphics.Color
import androidx.core.graphics.drawable.toBitmap
import androidx.core.graphics.get
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SignesDessinTest {
  private val contexte = InstrumentationRegistry.getInstrumentation().targetContext

  private fun Bitmap.bordsVides() = (0 until width).all { Color.alpha(this[it, 0]) == 0 && Color.alpha(this[it, height - 1]) == 0 } &&
    (0 until height).all { Color.alpha(this[0, it]) == 0 && Color.alpha(this[width - 1, it]) == 0 }

  @Test
  fun chaqueVoieResteDansSaCase() {
    val coupees = (2..510 step 2).filterNot { contexte.dessinerVoies(listOf(Voie(it, it))).bordsVides() }
    assertEquals(emptyList<Int>(), coupees)
  }

  @Test
  fun laVoieConseilleeEstPleineEtLAutrePale() {
    fun pleins(voie: Voie) = contexte.dessinerVoies(listOf(voie)).run { (0 until width).sumOf { x -> (0 until height).count { y -> Color.alpha(this[x, y]) == 255 } } }
    assertEquals(0, pleins(Voie(34, 0)))
    assertTrue(pleins(Voie(34, 32)) in 1 until pleins(Voie(34, 34)))
  }

  @Test
  fun chaqueRondPointTientDansLeCadre() {
    val rond = Manoeuvre(26, 1, 60.0, 2, "", "", "", "", "")
    val coupes = (0..360 step 5).filterNot { contexte.image(rond.copy(angle = it)).loadDrawable(contexte)!!.toBitmap().bordsVides() }
    assertEquals(emptyList<Int>(), coupes)
  }
}
