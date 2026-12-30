package fr.plbls.taniere

import android.os.Build
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.security.GeneralSecurityException
import java.security.ProviderException
import org.json.JSONException
import org.json.JSONObject

private const val NOM = "taniereAppli"

class Pont(private val activite: ComponentActivity) {
  var nouvelleOuverture = true

  fun poser(page: WebView, origine: String) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    WebViewCompat.addWebMessageListener(page, NOM, setOf(origine)) { _, message, _, principal, retour ->
      if (principal) message.data?.let { repondre(it, retour) }
    }
  }

  private fun repondre(texte: String, retour: JavaScriptReplyProxy) {
    val demande = try { JSONObject(texte) } catch (_: JSONException) { return }
    val envoyer = { champs: JSONObject -> retour.postMessage(champs.put("id", demande.optInt("id")).toString()) }
    when (demande.optString("action")) {
      "ouverture" -> {
        envoyer(JSONObject().put("nouvelle", nouvelleOuverture))
        nouvelleOuverture = false
      }
      "creer" -> envoyer(
        try {
          JSONObject().put("cle", Cle.creer(activite)).put("nom", Build.MODEL)
        } catch (_: GeneralSecurityException) {
          erreur("impossible")
        } catch (_: ProviderException) {
          erreur("impossible")
        },
      )
      "signer" -> try {
        Cle.signer(activite, demande.optString("defi")) { envoyer(it?.let { s -> JSONObject().put("signature", s) } ?: erreur("annule")) }
      } catch (_: CleAbsente) {
        envoyer(erreur("absente"))
      }
    }
  }

  private fun erreur(code: String) = JSONObject().put("erreur", code)
}
