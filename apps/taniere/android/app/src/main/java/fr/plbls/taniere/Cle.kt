package fr.plbls.taniere

import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import android.util.Base64
import androidx.activity.ComponentActivity
import androidx.core.content.ContextCompat
import java.security.GeneralSecurityException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.ProviderException
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec

private const val COFFRE = "AndroidKeyStore"
private const val ALIAS = "taniere-appareil"
private const val POINT = 65

class CleAbsente : Exception()

object Cle {
  fun creer(activite: ComponentActivity): String {
    val paire = if (activite.packageManager.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)) {
      try {
        generer(true)
      } catch (_: StrongBoxUnavailableException) {
        generer(false)
      }
    } else {
      generer(false)
    }
    return Base64.encodeToString((paire.public as ECPublicKey).encoded.takeLast(POINT).toByteArray(), Base64.NO_WRAP)
  }

  private fun generer(puceDediee: Boolean) = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, COFFRE).run {
    initialize(
      KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
        .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
        .setDigests(KeyProperties.DIGEST_SHA256)
        .setUserAuthenticationRequired(true)
        .setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL)
        .setIsStrongBoxBacked(puceDediee)
        .build(),
    )
    generateKeyPair()
  }

  @Throws(CleAbsente::class)
  fun signer(activite: ComponentActivity, defi: String, fin: (String?) -> Unit) {
    val signature = preparer()
    BiometricPrompt.Builder(activite)
      .setTitle(activite.getString(R.string.empreinte_titre))
      .setDescription(activite.getString(R.string.empreinte_texte))
      .setAllowedAuthenticators(BIOMETRIC_STRONG or DEVICE_CREDENTIAL)
      .setConfirmationRequired(false)
      .build()
      .authenticate(
        BiometricPrompt.CryptoObject(signature),
        CancellationSignal(),
        ContextCompat.getMainExecutor(activite),
        object : BiometricPrompt.AuthenticationCallback() {
          override fun onAuthenticationSucceeded(resultat: BiometricPrompt.AuthenticationResult) = fin(
            try {
              resultat.cryptoObject?.signature?.run {
                update(defi.toByteArray())
                Base64.encodeToString(sign(), Base64.NO_WRAP)
              }
            } catch (_: GeneralSecurityException) {
              null
            },
          )

          override fun onAuthenticationError(code: Int, texte: CharSequence?) = fin(null)
        },
      )
  }

  private fun preparer(): Signature = try {
    val cle = KeyStore.getInstance(COFFRE).apply { load(null) }.getKey(ALIAS, null) as? PrivateKey ?: throw CleAbsente()
    Signature.getInstance("SHA256withECDSA").apply { initSign(cle) }
  } catch (_: KeyPermanentlyInvalidatedException) {
    throw CleAbsente()
  } catch (_: GeneralSecurityException) {
    throw CleAbsente()
  } catch (_: ProviderException) {
    throw CleAbsente()
  }
}
