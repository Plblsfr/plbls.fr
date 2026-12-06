package fr.plbls.estompe

import android.content.Context
import androidx.mediarouter.app.MediaRouteChooserDialog
import androidx.mediarouter.app.MediaRouteControllerDialog
import com.google.android.gms.cast.CastMediaControlIntent
import com.google.android.gms.cast.MediaInfo
import com.google.android.gms.cast.MediaLoadRequestData
import com.google.android.gms.cast.MediaMetadata
import com.google.android.gms.cast.MediaSeekOptions
import com.google.android.gms.cast.MediaStatus
import com.google.android.gms.cast.MediaTrack
import com.google.android.gms.cast.framework.CastContext
import com.google.android.gms.cast.framework.CastOptions
import com.google.android.gms.cast.framework.CastSession
import com.google.android.gms.cast.framework.OptionsProvider
import com.google.android.gms.cast.framework.SessionManagerListener
import com.google.android.gms.cast.framework.SessionProvider
import com.google.android.gms.cast.framework.media.RemoteMediaClient
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import org.json.JSONObject

class OptionsDiffusion : OptionsProvider {
  override fun getCastOptions(context: Context): CastOptions =
    CastOptions.Builder().setReceiverApplicationId(CastMediaControlIntent.DEFAULT_MEDIA_RECEIVER_APPLICATION_ID).build()

  override fun getAdditionalSessionProviders(context: Context): List<SessionProvider>? = null
}

class Diffusion(private val activity: MainActivity) {
  @Volatile var pret = false
    private set
  private var contexte: CastContext? = null
  private var attente: JSONObject? = null
  private var client: RemoteMediaClient? = null
  private var etat = "disconnected"

  private val suivi = object : RemoteMediaClient.Callback() {
    override fun onStatusUpdated() = envoyer()
  }
  private val progression = RemoteMediaClient.ProgressListener { _, _ -> envoyer() }

  private val ecoute = object : SessionManagerListener<CastSession> {
    override fun onSessionStarting(session: CastSession) = changer("connecting")
    override fun onSessionStarted(session: CastSession, sessionId: String) = brancher(session)
    override fun onSessionResuming(session: CastSession, sessionId: String) = changer("connecting")
    override fun onSessionResumed(session: CastSession, wasSuspended: Boolean) = brancher(session)
    override fun onSessionStartFailed(session: CastSession, error: Int) = debrancher()
    override fun onSessionResumeFailed(session: CastSession, error: Int) = debrancher()
    override fun onSessionSuspended(session: CastSession, reason: Int) = debrancher()
    override fun onSessionEnding(session: CastSession) {}
    override fun onSessionEnded(session: CastSession, error: Int) = debrancher()
  }

  fun preparer() {
    if (GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(activity) != ConnectionResult.SUCCESS) return
    val c = try { CastContext.getSharedInstance(activity) } catch (e: Exception) { return }
    contexte = c
    c.sessionManager.addSessionManagerListener(ecoute, CastSession::class.java)
    c.sessionManager.currentCastSession?.takeIf { it.isConnected }?.let { brancher(it) }
    pret = true
  }

  fun liberer() {
    contexte?.sessionManager?.removeSessionManagerListener(ecoute, CastSession::class.java)
    detacher()
  }

  fun etat(): String = etat

  fun demarrer(json: String) {
    val media = try { JSONObject(json) } catch (e: Exception) { return }
    activity.runOnUiThread {
      val c = contexte ?: return@runOnUiThread
      val session = c.sessionManager.currentCastSession
      if (session != null && session.isConnected) {
        charger(session, media)
        return@runOnUiThread
      }
      val selecteur = c.mergedSelector ?: return@runOnUiThread
      attente = media
      MediaRouteChooserDialog(activity).apply { routeSelector = selecteur }.show()
    }
  }

  fun appareil() = activity.runOnUiThread {
    if (contexte?.sessionManager?.currentCastSession?.isConnected == true) MediaRouteControllerDialog(activity).show()
  }

  fun commande(op: String, secondes: Double) = activity.runOnUiThread {
    val c = client ?: return@runOnUiThread
    when (op) {
      "play" -> c.play()
      "pause" -> c.pause()
      "seek" -> c.seek(MediaSeekOptions.Builder().setPosition((secondes * 1000).toLong()).build())
      "stop" -> contexte?.sessionManager?.endCurrentSession(true)
    }
  }

  private fun brancher(session: CastSession) {
    detacher()
    client = session.remoteMediaClient?.also {
      it.registerCallback(suivi)
      it.addProgressListener(progression, 1000)
    }
    changer("connected")
    attente?.let { attente = null; charger(session, it) }
  }

  private fun debrancher() {
    detacher()
    attente = null
    changer("disconnected")
  }

  private fun detacher() {
    client?.let {
      it.unregisterCallback(suivi)
      it.removeProgressListener(progression)
    }
    client = null
  }

  private fun charger(session: CastSession, m: JSONObject) {
    val c = session.remoteMediaClient ?: return
    val meta = MediaMetadata(MediaMetadata.MEDIA_TYPE_MOVIE).apply { putString(MediaMetadata.KEY_TITLE, m.optString("titre")) }
    val sous = m.optJSONArray("sousTitres")
    val pistes = (0 until (sous?.length() ?: 0)).map { i ->
      val s = sous!!.getJSONObject(i)
      MediaTrack.Builder(i + 1L, MediaTrack.TYPE_TEXT)
        .setSubtype(MediaTrack.SUBTYPE_SUBTITLES)
        .setContentId(s.getString("url"))
        .setContentType("text/vtt")
        .setName(s.optString("label"))
        .apply { s.optString("langue").takeIf { it.isNotEmpty() }?.let { setLanguage(it) } }
        .build()
    }
    val info = MediaInfo.Builder(m.getString("url"))
      .setContentType(m.optString("type"))
      .setStreamType(MediaInfo.STREAM_TYPE_BUFFERED)
      .setMetadata(meta)
      .setMediaTracks(pistes)
      .build()
    val actif = m.optInt("sousTitre", -1)
    val requete = MediaLoadRequestData.Builder()
      .setMediaInfo(info)
      .setAutoplay(m.optBoolean("lecture", true))
      .setCurrentTime((m.optDouble("position", 0.0) * 1000).toLong())
      .apply { if (actif in pistes.indices) setActiveTrackIds(longArrayOf(actif + 1L)) }
      .build()
    c.load(requete)
  }

  private fun changer(e: String) {
    etat = e
    envoyer()
  }

  private fun envoyer() {
    val c = client
    val statut = c?.mediaStatus
    val o = JSONObject()
      .put("etat", etat)
      .put("position", (c?.approximateStreamPosition ?: 0L) / 1000.0)
      .put("lecture", statut?.playerState == MediaStatus.PLAYER_STATE_PLAYING || statut?.playerState == MediaStatus.PLAYER_STATE_BUFFERING)
      .put("fini", statut?.playerState == MediaStatus.PLAYER_STATE_IDLE && statut.idleReason == MediaStatus.IDLE_REASON_FINISHED)
    activity.versPage("window.estompeCast?.($o)")
  }
}
