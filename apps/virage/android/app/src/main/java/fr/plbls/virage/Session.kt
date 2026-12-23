package fr.plbls.virage

import android.content.Context
import android.net.Uri
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import androidx.core.net.toUri
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject

private const val CLIENT = "plbls-virage"
private const val RETOUR = "fr.plbls.virage:/callback"
private const val COFFRE = "AndroidKeyStore"
private const val ALIAS = "virage-session"
private const val CHIFFREMENT = "AES/GCM/NoPadding"
private const val IV = 12
private const val RENOUVELLEMENT = "renouvellement"
private const val ETAT = "etat"
private const val VERIFICATEUR = "verificateur"
private const val DEPUIS = "depuis"
private const val DELAI_CONNEXION_MS = 10 * 60_000
private const val MARGE_MS = 30_000

class Session(contexte: Context) {
  private val reserve = contexte.getSharedPreferences("session", Context.MODE_PRIVATE)
  private var acces: String? = null
  private var expiration = 0L
  val connecte = MutableStateFlow(reserve.contains(RENOUVELLEMENT))

  fun adresseConnexion(): Uri {
    val etat = hasard()
    val verificateur = hasard()
    reserve.edit {
      putString(ETAT, etat)
      putString(VERIFICATEUR, verificateur)
      putLong(DEPUIS, System.currentTimeMillis())
    }
    return (
      "${BuildConfig.KEYCLOAK_ISSUER}/protocol/openid-connect/auth?" + formulaire(
        "client_id" to CLIENT, "response_type" to "code", "scope" to "openid", "redirect_uri" to RETOUR,
        "state" to etat, "code_challenge" to defi(verificateur), "code_challenge_method" to "S256",
      )
      ).toUri()
  }

  @Synchronized
  @Throws(IOException::class)
  fun terminerConnexion(retour: Uri): Boolean {
    val etat = reserve.getString(ETAT, null)
    val verificateur = reserve.getString(VERIFICATEUR, null)
    val recente = System.currentTimeMillis() - reserve.getLong(DEPUIS, 0) < DELAI_CONNEXION_MS
    reserve.edit { remove(ETAT).remove(VERIFICATEUR).remove(DEPUIS) }
    val code = retour.getQueryParameter("code")
    if (etat == null || verificateur == null || !recente || code == null || retour.getQueryParameter("state") != etat) return false
    return jetons("grant_type" to "authorization_code", "code" to code, "code_verifier" to verificateur, "redirect_uri" to RETOUR)
  }

  @Synchronized
  @Throws(IOException::class)
  fun jeton(): String? {
    if (acces != null && System.currentTimeMillis() < expiration - MARGE_MS) return acces
    val renouvellement = reserve.getString(RENOUVELLEMENT, null)?.let(::dechiffrer)
    if (renouvellement == null) {
      connecte.value = false
      return null
    }
    return if (jetons("grant_type" to "refresh_token", "refresh_token" to renouvellement)) acces else null
  }

  private fun jetons(vararg champs: Pair<String, String>): Boolean {
    val reponse = requete(
      "${BuildConfig.KEYCLOAK_ISSUER}/protocol/openid-connect/token",
      formulaire("client_id" to CLIENT, *champs),
      "application/x-www-form-urlencoded",
    )
    if (reponse.statut == 400 || reponse.statut == 401) {
      acces = null
      reserve.edit { remove(RENOUVELLEMENT) }
      connecte.value = false
      return false
    }
    if (reponse.statut != 200) throw IOException("connexion ${reponse.statut}")
    val corps = JSONObject(reponse.corps)
    acces = corps.getString("access_token")
    expiration = System.currentTimeMillis() + corps.getLong("expires_in") * 1000
    corps.optString("refresh_token").takeIf(String::isNotEmpty)?.let { recu ->
      reserve.edit { putString(RENOUVELLEMENT, chiffrer(recu)) }
    }
    connecte.value = true
    return true
  }

  private fun cle(): SecretKey {
    val coffre = KeyStore.getInstance(COFFRE).apply { load(null) }
    (coffre.getKey(ALIAS, null) as? SecretKey)?.let { return it }
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, COFFRE).run {
      init(
        KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
          .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
          .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
          .setKeySize(256)
          .build(),
      )
      generateKey()
    }
  }

  private fun chiffrer(texte: String): String? = try {
    val chiffre = Cipher.getInstance(CHIFFREMENT).apply { init(Cipher.ENCRYPT_MODE, cle()) }
    Base64.encodeToString(chiffre.iv + chiffre.doFinal(texte.toByteArray()), Base64.NO_WRAP)
  } catch (_: GeneralSecurityException) {
    null
  }

  private fun dechiffrer(texte: String): String? = try {
    val octets = Base64.decode(texte, Base64.NO_WRAP)
    val chiffre = Cipher.getInstance(CHIFFREMENT).apply { init(Cipher.DECRYPT_MODE, cle(), GCMParameterSpec(128, octets, 0, IV)) }
    String(chiffre.doFinal(octets, IV, octets.size - IV))
  } catch (_: GeneralSecurityException) {
    null
  }
}

private fun hasard() = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(SecureRandom()::nextBytes))

fun defi(verificateur: String): String =
  java.util.Base64.getUrlEncoder().withoutPadding()
    .encodeToString(MessageDigest.getInstance("SHA-256").digest(verificateur.toByteArray()))
