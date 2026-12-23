package fr.plbls.virage

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import androidx.core.content.edit
import java.util.Locale
import kotlinx.coroutines.flow.MutableStateFlow

private const val MUET = "muet"
private val DECIMALE = Regex("(\\d)\\.(\\d)")

class Voix(private val contexte: Context) {
  private val reglages = contexte.getSharedPreferences("reglages", Context.MODE_PRIVATE)
  private val audio = contexte.getSystemService(AudioManager::class.java)
  private val usage = AudioAttributes.Builder()
    .setUsage(AudioAttributes.USAGE_ASSISTANCE_NAVIGATION_GUIDANCE)
    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
    .build()
  private val attention = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK).setAudioAttributes(usage).build()
  private var moteur: TextToSpeech? = null
  private var enAttente: String? = null
  val muette = MutableStateFlow(reglages.getBoolean(MUET, false))
  val absente = MutableStateFlow(false)

  fun ouvrir() {
    if (moteur != null) return
    absente.value = false
    moteur = TextToSpeech(contexte) { etat -> contexte.mainExecutor.execute { preparer(etat) } }
  }

  private fun preparer(etat: Int) {
    val moteur = moteur ?: return
    if (etat != TextToSpeech.SUCCESS || moteur.setLanguage(Locale.FRANCE) < TextToSpeech.LANG_AVAILABLE) {
      absente.value = true
      fermer()
      return
    }
    moteur.setAudioAttributes(usage)
    moteur.setOnUtteranceProgressListener(
      object : UtteranceProgressListener() {
        override fun onStart(id: String?) = Unit

        override fun onDone(id: String?) = rendreLeSon()

        override fun onStop(id: String?, interrompue: Boolean) = rendreLeSon()

        @Deprecated("Deprecated in Java")
        override fun onError(id: String?) = rendreLeSon()
      },
    )
    prete = true
    enAttente?.let(::dire)
    enAttente = null
  }

  private var prete = false

  fun dire(texte: String) {
    if (muette.value) return
    if (!prete) {
      enAttente = texte
      return
    }
    audio.requestAudioFocus(attention)
    if (moteur?.speak(texte.replace(DECIMALE, "$1,$2"), TextToSpeech.QUEUE_ADD, null, "consigne") != TextToSpeech.SUCCESS) rendreLeSon()
  }

  fun basculer() {
    muette.value = !muette.value
    reglages.edit { putBoolean(MUET, muette.value) }
    if (muette.value) moteur?.stop()
  }

  fun fermer() {
    moteur?.shutdown()
    moteur = null
    prete = false
    enAttente = null
    rendreLeSon()
  }

  private fun rendreLeSon() {
    if (moteur?.isSpeaking != true) audio.abandonAudioFocusRequest(attention)
  }
}
