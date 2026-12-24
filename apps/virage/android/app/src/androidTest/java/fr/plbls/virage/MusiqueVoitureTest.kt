package fr.plbls.virage

import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.SystemClock
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.CopyOnWriteArrayList
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

private const val ATTENTE_MAX_MS = 30_000L

@RunWith(AndroidJUnit4::class)
class MusiqueVoitureTest {
  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val virage = instrumentation.targetContext.virage
  private val recues = CopyOnWriteArrayList<Musique?>()
  private val portee = CoroutineScope(Dispatchers.Main)
  private lateinit var lecteur: MediaSession

  @Before
  fun ouvrir() {
    acces("allow_listener")
    attendre { virage.musiqueAutorisee() }
    lecteur = MediaSession(virage, "essai").apply { isActive = true }
  }

  @After
  fun fermer() {
    portee.cancel()
    lecteur.release()
    virage.reglages[Reglage.MUSIQUE] = false
    acces("disallow_listener")
  }

  @Test
  fun leTitreSuitLeLecteurEtSEteint() {
    virage.reglages[Reglage.MUSIQUE] = false
    jouer("Veridis Quo", PlaybackState.STATE_PLAYING)
    portee.launch { virage.suivreMusique(recues::add) }
    attendre { recues.isNotEmpty() }
    assertEquals(listOf(null), recues.toList())
    virage.reglages[Reglage.MUSIQUE] = true
    attendre { recues.last() == Musique("Veridis Quo", "Daft Punk") }
    jouer("Voyager", PlaybackState.STATE_PLAYING)
    attendre { recues.last() == Musique("Voyager", "Daft Punk") }
    jouer("Voyager", PlaybackState.STATE_PAUSED)
    attendre { recues.last() == null }
    jouer("Voyager", PlaybackState.STATE_PLAYING)
    attendre { recues.last() != null }
    acces("disallow_listener")
    attendre { recues.last() == null }
    assertFalse(virage.musiqueVisible())
  }

  private fun jouer(titre: String, etat: Int) {
    lecteur.setMetadata(
      MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, titre).putString(MediaMetadata.METADATA_KEY_ARTIST, "Daft Punk").build(),
    )
    lecteur.setPlaybackState(PlaybackState.Builder().setState(etat, 0, 1f).build())
  }

  private fun acces(ordre: String) =
    instrumentation.uiAutomation.executeShellCommand("cmd notification $ordre ${virage.ecouteMusique().flattenToString()}").close()

  private fun attendre(condition: () -> Boolean) {
    val fin = SystemClock.uptimeMillis() + ATTENTE_MAX_MS
    while (SystemClock.uptimeMillis() < fin && !condition()) SystemClock.sleep(200)
    assertTrue("Reçu : $recues", condition())
  }
}
