package fr.plbls.virage

import android.content.Intent
import android.view.View
import android.view.inspector.WindowInspector
import android.widget.EditText
import android.widget.LinearLayout
import androidx.core.view.isVisible
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ParametresTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val virage = instrumentation.targetContext.virage
  private val favoris = listOf(Lieu("Gare", "Lyon", 45.7605, 4.86), Lieu("Plage", "Annecy", 45.905, 6.145))

  @Before
  fun ouvrir() {
    favoris.forEach { virage.carnet.garder(Repere.FAVORI, it) }
    virage.reglages.consommation = null
    instrumentation.startActivitySync(Intent(virage, EcranParametres::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
  }

  @After
  fun ranger() = favoris.forEach { virage.carnet.retirer(Repere.FAVORI, it) }

  @Test
  fun annulerRemetLeLieuSupprimeASaPlace() {
    val avant = virage.carnet.lieux(Repere.FAVORI)
    val rang = Repere.entries.filter { it != Repere.FAVORI }.sumOf { virage.carnet.lieux(it).size + 1 }
    faire { trouver<LinearLayout>(R.id.lieux).getChildAt(rang).performClick() }
    faire { trouver<View>(android.R.id.button3).performClick() }
    assertEquals(avant.drop(1), virage.carnet.lieux(Repere.FAVORI))
    faire { trouver<View>(R.id.annuler).performClick() }
    assertEquals(avant, virage.carnet.lieux(Repere.FAVORI))
  }

  @Test
  fun uneConsommationRefuseeLaisseLaFenetreOuverte() {
    faire { trouver<View>(R.id.consommation).performClick() }
    enregistrer("65")
    assertNull(virage.reglages.consommation)
    assertTrue(trouver<View>(R.id.erreur).isVisible)
    assertEquals("65", trouver<EditText>(R.id.champ).text.toString())
    enregistrer("6,5")
    assertEquals(6.5, virage.reglages.consommation!!, 0.0)
  }

  private fun enregistrer(texte: String) = faire {
    trouver<EditText>(R.id.champ).setText(texte)
    trouver<View>(android.R.id.button1).performClick()
  }

  private fun faire(geste: () -> Unit) {
    instrumentation.runOnMainSync(geste)
    instrumentation.waitForIdleSync()
  }

  private fun <T : View> trouver(id: Int): T = WindowInspector.getGlobalWindowViews().asReversed().firstNotNullOf { it.findViewById(id) }
}
