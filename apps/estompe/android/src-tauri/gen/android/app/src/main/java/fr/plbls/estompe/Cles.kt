package fr.plbls.estompe

import android.app.Activity
import androidx.core.content.ContextCompat
import androidx.credentials.CreateCredentialResponse
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.domerrors.InvalidStateError
import androidx.credentials.exceptions.publickeycredential.CreatePublicKeyCredentialDomException
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

object Cles {
  private const val ATTENTE_MINUTES = 5L

  fun creer(activity: Activity, options: String): JSONObject {
    val demande = try { CreatePublicKeyCredentialRequest(options) } catch (e: IllegalArgumentException) { return refus("DataError") }
    val fin = CountDownLatch(1)
    var reponse = refus("NotAllowedError")
    val retour = object : CredentialManagerCallback<CreateCredentialResponse, CreateCredentialException> {
      override fun onResult(result: CreateCredentialResponse) {
        reponse = if (result is CreatePublicKeyCredentialResponse) JSONObject().put("status", 200).put("reponse", result.registrationResponseJson) else refus("UnknownError")
        fin.countDown()
      }

      override fun onError(e: CreateCredentialException) {
        reponse = refus(nom(e))
        fin.countDown()
      }
    }
    activity.runOnUiThread {
      CredentialManager.create(activity).createCredentialAsync(activity, demande, null, ContextCompat.getMainExecutor(activity), retour)
    }
    fin.await(ATTENTE_MINUTES, TimeUnit.MINUTES)
    return reponse
  }

  private fun nom(e: CreateCredentialException): String = when {
    e is CreateCredentialCancellationException -> "NotAllowedError"
    e is CreatePublicKeyCredentialDomException && e.domError is InvalidStateError -> "InvalidStateError"
    else -> "UnknownError"
  }

  private fun refus(nom: String): JSONObject = JSONObject().put("status", 400).put("error", nom)
}
