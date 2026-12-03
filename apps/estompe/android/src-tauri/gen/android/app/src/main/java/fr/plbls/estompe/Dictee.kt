package fr.plbls.estompe

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import org.json.JSONObject

class Dictee(private val activity: MainActivity) {
  private var reco: SpeechRecognizer? = null
  private var langue = "fr-FR"
  @Volatile private var actif = false

  fun disponible(): Boolean = Build.VERSION.SDK_INT >= 31 && SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)

  fun demarrer(l: String): String {
    if (!disponible()) return "La reconnaissance vocale sur l’appareil n’est pas disponible."
    if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
      activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 3) }
      return "Autorise le micro, puis réessaie."
    }
    langue = l.ifBlank { "fr-FR" }
    activity.runOnUiThread {
      actif = true
      ecouter()
    }
    return ""
  }

  fun arreter() {
    activity.runOnUiThread {
      if (!actif) return@runOnUiThread
      actif = false
      reco?.stopListening() ?: evenement("fin", "")
    }
  }

  fun couper() {
    activity.runOnUiThread {
      val etait = actif || reco != null
      actif = false
      liberer()
      if (etait) evenement("fin", "")
    }
  }

  private fun ecouter() {
    val r = reco ?: (if (Build.VERSION.SDK_INT >= 31) SpeechRecognizer.createOnDeviceSpeechRecognizer(activity) else return).also {
      it.setRecognitionListener(ecoute)
      reco = it
    }
    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
      putExtra(RecognizerIntent.EXTRA_LANGUAGE, langue)
      putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
      putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
      putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 2500L)
    }
    r.startListening(intent)
  }

  private fun liberer() {
    reco?.destroy()
    reco = null
  }

  private fun evenement(type: String, texte: String) {
    activity.versPage("window.__griffonDictee?.(${JSONObject().put("type", type).put("texte", texte)})")
  }

  private fun texte(b: Bundle?): String = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()

  private fun message(code: Int): String = when (code) {
    12, 13 -> "Le français n’est pas installé pour la reconnaissance sur l’appareil : ajoute-le dans les réglages de saisie vocale d’Android."
    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "Autorise le micro, puis réessaie."
    SpeechRecognizer.ERROR_AUDIO -> "Le micro n’est pas disponible."
    SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> "La reconnaissance vocale est déjà utilisée par une autre application."
    else -> "La dictée s’est arrêtée (erreur $code)."
  }

  private val ecoute = object : RecognitionListener {
    override fun onReadyForSpeech(params: Bundle?) {}
    override fun onBeginningOfSpeech() {}
    override fun onRmsChanged(rmsdB: Float) {}
    override fun onBufferReceived(buffer: ByteArray?) {}
    override fun onEndOfSpeech() {}
    override fun onEvent(eventType: Int, params: Bundle?) {}
    override fun onPartialResults(partialResults: Bundle?) {
      val t = texte(partialResults)
      if (t.isNotBlank()) evenement("partiel", t)
    }
    override fun onResults(results: Bundle?) {
      val t = texte(results)
      if (t.isNotBlank()) evenement("final", t)
      if (actif) ecouter() else { liberer(); evenement("fin", "") }
    }
    override fun onError(error: Int) {
      val silence = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
      if (actif && silence) { ecouter(); return }
      val arrete = !actif
      actif = false
      liberer()
      evenement("fin", if (arrete || silence || error == SpeechRecognizer.ERROR_CLIENT) "" else message(error))
    }
  }
}
