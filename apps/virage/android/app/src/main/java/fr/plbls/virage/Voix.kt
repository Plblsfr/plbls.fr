package fr.plbls.virage

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.SystemClock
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
  private var enAttente: Pair<String, Parole>? = null
  private val file = FileVocale()
  private var numero = 0L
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

        override fun onDone(id: String?) = finir(id)

        override fun onStop(id: String?, interrompue: Boolean) = finir(id)

        @Deprecated("Deprecated in Java")
        override fun onError(id: String?) = finir(id)
      },
    )
    prete = true
    enAttente?.let { (texte, parole) -> dire(texte, parole) }
    enAttente = null
  }

  private var prete = false

  fun dire(texte: String, parole: Parole = Parole.ALERTE) {
    if (muette.value) return
    if (!prete) {
      enAttente = texte to parole
      return
    }
    file.ajouter(texte, parole, SystemClock.elapsedRealtime())
    parler()
  }

  private fun parler() {
    if (file.occupee(SystemClock.elapsedRealtime())) return
    while (true) {
      val message = file.suivant(SystemClock.elapsedRealtime()) ?: return rendreLeSon()
      audio.requestAudioFocus(attention)
      if (moteur?.speak(message.texte.replace(DECIMALE, "$1,$2"), TextToSpeech.QUEUE_FLUSH, null, "${++numero}") == TextToSpeech.SUCCESS) return
      file.finir()
    }
  }

  private fun finir(id: String?) = contexte.mainExecutor.execute {
    if (id == "$numero") {
      file.finir()
      parler()
    }
  }

  fun basculer() {
    muette.value = !muette.value
    reglages.edit { putBoolean(MUET, muette.value) }
    if (muette.value) {
      file.vider()
      moteur?.stop()
    }
  }

  fun fermer() {
    moteur?.shutdown()
    moteur = null
    prete = false
    enAttente = null
    file.vider()
    rendreLeSon()
  }

  private fun rendreLeSon() {
    audio.abandonAudioFocusRequest(attention)
  }
}
