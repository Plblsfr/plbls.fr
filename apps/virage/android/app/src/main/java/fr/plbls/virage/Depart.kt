package fr.plbls.virage

import android.app.Application
import android.content.Context
import android.location.Location
import android.net.Uri
import androidx.core.content.edit
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException

private const val PAUSE_DE_FRAPPE_MS = 300L
private const val LETTRES_MIN = 3
private const val ESSENCE = "essence"

sealed interface Etat {
  data object Accueil : Etat

  data class Recherche(val lieux: List<Lieu> = emptyList(), val message: Int? = null) : Etat

  data class Proches(
    val genre: Genre,
    val essence: Essence,
    val lieux: List<Lieu> = emptyList(),
    val message: Int? = R.string.recherche_en_cours,
    val connexion: Boolean = false,
  ) : Etat

  data class Choix(
    val arrivee: Lieu,
    val trajets: List<Trajet> = emptyList(),
    val choisi: Int = 0,
    val message: Int? = null,
    val connexion: Boolean = false,
  ) : Etat
}

class Depart(application: Application) : AndroidViewModel(application) {
  private val courant = MutableStateFlow<Etat>(Etat.Accueil)
  val etat: StateFlow<Etat> = courant.asStateFlow()
  private val reglages = application.getSharedPreferences("reglages", Context.MODE_PRIVATE)
  private var tache: Job? = null

  fun accueil() {
    tache?.cancel()
    courant.value = Etat.Accueil
  }

  fun chercher(texte: String, pres: Location?) {
    tache?.cancel()
    val precedents = (courant.value as? Etat.Recherche)?.lieux.orEmpty()
    if (texte.trim().length < LETTRES_MIN) {
      courant.value = Etat.Recherche()
      return
    }
    courant.value = Etat.Recherche(precedents)
    tache = viewModelScope.launch {
      delay(PAUSE_DE_FRAPPE_MS)
      courant.value = try {
        val lieux = withContext(Dispatchers.IO) { chercherLieux(texte.trim(), pres) }
        Etat.Recherche(lieux, R.string.aucun_lieu.takeIf { lieux.isEmpty() })
      } catch (_: IOException) {
        Etat.Recherche(message = R.string.recherche_impossible)
      } catch (_: JSONException) {
        Etat.Recherche(message = R.string.recherche_impossible)
      }
    }
  }

  fun montrer(genre: Genre, ici: Location?, essence: Essence = essencePreferee()) {
    tache?.cancel()
    reglages.edit { putString(ESSENCE, essence.name) }
    val attente = Etat.Proches(genre, essence)
    courant.value = attente
    if (ici == null) {
      courant.value = attente.copy(message = R.string.position_attendue)
      return
    }
    tache = viewModelScope.launch {
      courant.value = try {
        val session = getApplication<Virage>().session
        val lieux = withContext(Dispatchers.IO) { demanderProches(session, genre, essence, ici) }
        attente.copy(lieux = lieux, message = R.string.aucun_proche.takeIf { lieux.isEmpty() })
      } catch (_: NonConnecte) {
        attente.copy(message = R.string.connexion_lieux, connexion = true)
      } catch (refus: Refus) {
        attente.copy(message = refus.raison)
      } catch (_: IOException) {
        attente.copy(message = R.string.sans_reseau)
      } catch (_: JSONException) {
        attente.copy(message = R.string.service_indisponible)
      }
    }
  }

  private fun essencePreferee() = Essence.entries.find { it.name == reglages.getString(ESSENCE, null) } ?: Essence.E10

  fun aller(arrivee: Lieu, depart: Location?) {
    tache?.cancel()
    if (depart == null) {
      courant.value = Etat.Choix(arrivee, message = R.string.position_attendue)
      return
    }
    courant.value = Etat.Choix(arrivee)
    tache = viewModelScope.launch {
      courant.value = try {
        val session = getApplication<Virage>().session
        Etat.Choix(arrivee, withContext(Dispatchers.IO) { demanderTrajets(session, depart.latitude, depart.longitude, arrivee) })
      } catch (_: NonConnecte) {
        Etat.Choix(arrivee, message = R.string.connexion_requise, connexion = true)
      } catch (refus: Refus) {
        Etat.Choix(arrivee, message = refus.raison)
      } catch (_: IOException) {
        Etat.Choix(arrivee, message = R.string.sans_reseau)
      } catch (_: JSONException) {
        Etat.Choix(arrivee, message = R.string.service_indisponible)
      }
    }
  }

  fun choisir(indice: Int) {
    (courant.value as? Etat.Choix)?.let { courant.value = it.copy(choisi = indice) }
  }

  fun connecter(retour: Uri, depart: Location?) {
    val avant = courant.value
    tache?.cancel()
    tache = viewModelScope.launch {
      val connecte = try {
        withContext(Dispatchers.IO) { getApplication<Virage>().session.terminerConnexion(retour) }
      } catch (_: IOException) {
        false
      } catch (_: JSONException) {
        false
      }
      when {
        avant is Etat.Choix && connecte -> aller(avant.arrivee, depart)
        avant is Etat.Choix -> courant.value = avant.copy(message = R.string.connexion_echouee, connexion = true)
        avant is Etat.Proches && connecte -> montrer(avant.genre, depart, avant.essence)
        avant is Etat.Proches -> courant.value = avant.copy(message = R.string.connexion_echouee, connexion = true)
      }
    }
  }
}
