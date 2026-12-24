package fr.plbls.virage

import java.io.IOException
import java.net.SocketTimeoutException
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.concurrent.thread
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONObject

private const val MARGE_MS = 30_000

interface Coffre {
  val plein: Boolean

  @Throws(IOException::class)
  fun lire(): String?

  fun garder(jeton: String)

  fun vider()
}

class Jetons(private val coffre: Coffre, private val demander: (Array<out Pair<String, String>>) -> Reponse) {
  private var acces: String? = null
  private var expiration = 0L
  private var renouvellement: String? = null
  private var enCours: FutureTask<String?>? = null
  val connecte = MutableStateFlow(coffre.plein)

  @Throws(IOException::class)
  fun acces(attenteMs: Int): String? {
    val tache = synchronized(this) {
      if (acces != null && System.currentTimeMillis() < expiration - MARGE_MS) return acces
      enCours?.takeUnless { it.isDone } ?: FutureTask(::renouveler).also {
        enCours = it
        thread(isDaemon = true, name = "session") { it.run() }
      }
    }
    return try {
      tache.get(attenteMs.toLong(), TimeUnit.MILLISECONDS)
    } catch (_: TimeoutException) {
      throw SocketTimeoutException("connexion")
    } catch (echec: ExecutionException) {
      throw echec.cause ?: echec
    }
  }

  @Throws(IOException::class)
  fun echanger(vararg champs: Pair<String, String>): Boolean {
    val reponse = demander(champs)
    return synchronized(this) { retenir(reponse) }
  }

  @Synchronized
  fun oublier(): String? {
    val dernier = try {
      renouvellement ?: coffre.lire()
    } catch (_: IOException) {
      null
    }
    effacer()
    return dernier
  }

  private fun renouveler(): String? {
    val ancien = synchronized(this) {
      renouvellement = renouvellement ?: coffre.lire()
      renouvellement ?: return null.also { effacer() }
    }
    val reponse = demander(arrayOf("grant_type" to "refresh_token", "refresh_token" to ancien))
    return synchronized(this) {
      if (renouvellement === ancien) retenir(reponse)
      acces
    }
  }

  private fun retenir(reponse: Reponse): Boolean {
    if (reponse.statut == 400 || reponse.statut == 401) {
      effacer()
      return false
    }
    if (reponse.statut != 200) throw IOException("connexion ${reponse.statut}")
    val corps = JSONObject(reponse.corps)
    acces = corps.getString("access_token")
    expiration = System.currentTimeMillis() + corps.getLong("expires_in") * 1000
    corps.optString("refresh_token").takeIf(String::isNotEmpty)?.let {
      renouvellement = it
      coffre.garder(it)
    }
    connecte.value = true
    return true
  }

  private fun effacer() {
    acces = null
    renouvellement = null
    coffre.vider()
    connecte.value = false
  }
}
