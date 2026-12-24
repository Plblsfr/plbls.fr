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
  private val attention = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
    .setAudioAttributes(usage)
    .setAcceptsDelayedFocusGain(true)
    .setOnAudioFocusChangeListener(::changerLeSon)
    .build()
  private var moteur: TextToSpeech? = null
  private val file = FileVocale { geste, message ->
    contexte.virage.journal.noter("voix", "geste" to geste, "n" to message.numero, "parole" to message.parole.name)
  }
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
    parler()
  }

  private var prete = false

  fun dire(texte: String) = dire(Parole.ALERTE) { texte }

  fun dire(parole: Parole, texte: () -> String?) {
    if (muette.value) return
    file.ajouter(parole, SystemClock.elapsedRealtime(), texte)
    parler()
  }

  private fun parler() {
    if (!prete || file.occupee(SystemClock.elapsedRealtime())) return
    while (true) {
      val texte = file.suivant(SystemClock.elapsedRealtime()) ?: return rendreLeSon()
      if (audio.requestAudioFocus(attention) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return file.reporter()
      if (moteur?.speak(texte.replace(DECIMALE, "$1,$2"), TextToSpeech.QUEUE_FLUSH, null, "${++numero}") == TextToSpeech.SUCCESS) return
      file.finir()
    }
  }

  private fun changerLeSon(changement: Int) {
    if (changement == AudioManager.AUDIOFOCUS_LOSS || changement == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
      numero++
      file.reporter()
      moteur?.stop()
    }
    if (changement == AudioManager.AUDIOFOCUS_LOSS || changement == AudioManager.AUDIOFOCUS_GAIN) parler()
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
    file.vider()
    rendreLeSon()
  }

  private fun rendreLeSon() {
    audio.abandonAudioFocusRequest(attention)
  }
}
