package fr.plbls.virage

import android.app.NotificationManager
import android.content.ComponentName
import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.service.notification.NotificationListenerService
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flow

private const val VERIFICATION_MS = 2_000L

class EcouteMusique : NotificationListenerService()

data class Musique(val titre: String, val artiste: String)

data class Ecoute(val joue: Boolean, val titre: String?, val artiste: String?)

fun enCours(lectures: List<Ecoute>) = lectures.firstOrNull { it.joue && !it.titre.isNullOrBlank() }
  ?.let { Musique(it.titre.orEmpty().trim(), it.artiste.orEmpty().trim()) }

fun Context.ecouteMusique() = ComponentName(this, EcouteMusique::class.java)

fun Context.musiqueAutorisee() = getSystemService(NotificationManager::class.java).isNotificationListenerAccessGranted(ecouteMusique())

fun Virage.musiqueVisible() = reglages[Reglage.MUSIQUE] && musiqueAutorisee()

suspend fun Virage.suivreMusique(montrer: (Musique?) -> Unit) = flow {
  while (true) {
    emit(musiqueVisible())
    delay(VERIFICATION_MS)
  }
}.distinctUntilChanged().collectLatest { visible ->
  if (visible) musiques().distinctUntilChanged().collect { montrer(it) } else montrer(null)
}

private fun Context.musiques(): Flow<Musique?> = callbackFlow {
  val service = getSystemService(MediaSessionManager::class.java)
  var lecteurs = emptyList<MediaController>()
  val suivi = object : MediaController.Callback() {
    override fun onMetadataChanged(infos: MediaMetadata?) = envoyer()

    override fun onPlaybackStateChanged(etat: PlaybackState?) = envoyer()

    fun envoyer() {
      trySend(enCours(lecteurs.map(::lire)))
    }
  }
  val sessions = MediaSessionManager.OnActiveSessionsChangedListener { actives ->
    lecteurs.forEach { it.unregisterCallback(suivi) }
    lecteurs = actives.orEmpty().onEach { it.registerCallback(suivi) }
    suivi.envoyer()
  }
  try {
    service.addOnActiveSessionsChangedListener(sessions, ecouteMusique())
    sessions.onActiveSessionsChanged(service.getActiveSessions(ecouteMusique()))
  } catch (_: SecurityException) {
    trySend(null)
  }
  awaitClose {
    service.removeOnActiveSessionsChangedListener(sessions)
    lecteurs.forEach { it.unregisterCallback(suivi) }
  }
}

private fun lire(lecteur: MediaController): Ecoute {
  val infos = lecteur.metadata
  fun champ(vararg cles: String) = cles.firstNotNullOfOrNull { cle -> infos?.getText(cle)?.toString()?.takeIf(String::isNotBlank) }
  return Ecoute(
    lecteur.playbackState?.state == PlaybackState.STATE_PLAYING,
    champ(MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE),
    champ(MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE),
  )
}
