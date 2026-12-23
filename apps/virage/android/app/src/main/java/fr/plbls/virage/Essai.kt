package fr.plbls.virage

import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONException

data class Essai<T>(val valeur: T? = null, val raison: Int? = null, val connexion: Boolean = false)

suspend fun <T> tenter(connexion: Int = R.string.connexion_requise, demande: () -> T): Essai<T> = try {
  Essai(withContext(Dispatchers.IO) { demande() })
} catch (_: NonConnecte) {
  Essai(raison = connexion, connexion = true)
} catch (refus: Refus) {
  Essai(raison = refus.raison)
} catch (_: IOException) {
  Essai(raison = R.string.sans_reseau)
} catch (_: JSONException) {
  Essai(raison = R.string.service_indisponible)
}
