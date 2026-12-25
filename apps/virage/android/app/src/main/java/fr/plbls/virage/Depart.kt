package fr.plbls.virage

import android.app.Application
import android.location.Location
import android.net.Uri
import android.view.accessibility.AccessibilityManager
import android.widget.Toast
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

const val PAUSE_DE_FRAPPE_MS = 300L
const val LETTRES_MIN = 3
private const val ATTENTE_VISIBLE_MS = 500L
private const val ANNULABLE_MS = 6_000

data class Echec(val titre: Int, val detail: Int, val connexion: Boolean = false)

fun expliquer(essai: Essai<*>, enLigne: Boolean) = when {
  essai.connexion -> Echec(R.string.recherche_refusee, R.string.connexion_recherche, connexion = true)
  !enLigne -> Echec(R.string.recherche_hors_ligne, R.string.recherche_hors_ligne_detail)
  essai.raison == null || essai.raison == R.string.sans_reseau || essai.raison == R.string.service_indisponible ->
    Echec(R.string.recherche_muette, R.string.recherche_muette_detail)
  else -> Echec(R.string.recherche_refusee, essai.raison)
}

sealed interface Etat {
  data object Accueil : Etat

  data class Recherche(
    val lieux: List<Lieu> = emptyList(),
    val message: Int? = null,
    val derniers: Boolean = false,
    val pour: Repere? = null,
    val liste: Repere? = null,
    val attente: Boolean = false,
    val panne: Echec? = null,
    val annuler: (() -> Unit)? = null,
  ) : Etat

  data class Proches(
    val genre: Genre,
    val essence: Essence,
    val lieux: List<Lieu> = emptyList(),
    val message: Int? = R.string.recherche_en_cours,
    val connexion: Boolean = false,
    val surTrajet: Boolean = false,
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
  private val virage = application.virage
  private var tache: Job? = null
  private var cherche = ""

  fun accueil() {
    tache?.cancel()
    courant.value = Etat.Accueil
  }

  fun chercher(texte: String, pres: Location?) {
    tache?.cancel()
    cherche = texte
    val avant = courant.value as? Etat.Recherche
    if (texte.trim().length < LETTRES_MIN) {
      courant.value = derniers(avant?.pour, pres)
      return
    }
    val attente = Etat.Recherche(
      avant?.lieux.orEmpty().takeUnless { avant?.derniers == true || avant?.liste != null }.orEmpty(),
      pour = avant?.pour,
      attente = avant != null && (avant.attente || avant.panne != null),
    )
    courant.value = attente
    tache = viewModelScope.launch {
      delay(PAUSE_DE_FRAPPE_MS)
      val lenteur = launch {
        delay(ATTENTE_VISIBLE_MS)
        courant.value = attente.copy(lieux = emptyList(), attente = true)
      }
      val essai = tenter { chercherLieux(virage.session, texte.trim(), pres) }
      lenteur.cancel()
      val lieux = essai.valeur
      courant.value = Etat.Recherche(
        lieux.orEmpty(),
        message = R.string.aucun_lieu.takeIf { lieux?.isEmpty() == true },
        pour = attente.pour,
        panne = if (lieux == null) expliquer(essai, virage.enLigne()) else null,
      )
    }
  }

  private fun ici() = virage.positions.replayCache.lastOrNull()

  private fun derniers(pour: Repere?, pres: Location? = ici()) =
    Etat.Recherche(virage.carnet.derniers.value.depuis(pres), derniers = true, pour = pour)

  fun definir(repere: Repere) {
    tache?.cancel()
    courant.value = derniers(repere)
  }

  fun lister(repere: Repere) {
    tache?.cancel()
    courant.value = Etat.Recherche(virage.carnet.lieux(repere).depuis(ici()), liste = repere)
  }

  fun oublier(lieu: Lieu) {
    virage.carnet.oublier(lieu)
    (courant.value as? Etat.Recherche)?.let { if (it.derniers) courant.value = derniers(it.pour) }
  }

  fun oublier() {
    val pour = (courant.value as? Etat.Recherche)?.pour
    tache?.cancel()
    courant.value = derniers(pour).copy(lieux = emptyList(), message = R.string.derniers_effaces, annuler = virage.carnet.oublier())
    val delai = virage.getSystemService(AccessibilityManager::class.java)
      .getRecommendedTimeoutMillis(ANNULABLE_MS, AccessibilityManager.FLAG_CONTENT_TEXT or AccessibilityManager.FLAG_CONTENT_CONTROLS)
    tache = viewModelScope.launch {
      delay(delai.toLong())
      courant.value = derniers(pour)
    }
  }

  fun annuler() {
    val etat = courant.value as? Etat.Recherche ?: return
    tache?.cancel()
    etat.annuler?.invoke()
    courant.value = derniers(etat.pour)
  }

  fun montrer(genre: Genre, essence: Essence = virage.reglages.essence, surTrajet: Boolean = false) {
    tache?.cancel()
    virage.reglages.essence = essence
    val attente = Etat.Proches(genre, essence, surTrajet = surTrajet)
    courant.value = attente
    tache = viewModelScope.launch {
      val ici = virage.positionFraiche()
      if (ici == null) {
        courant.value = attente.copy(message = R.string.position_attendue)
        return@launch
      }
      val essai = if (surTrajet) virage.stationsDuTrajet(essence)
      else tenter(R.string.connexion_lieux) { demanderProches(virage.session, genre, essence, ici) }
      val lieux = essai.valeur.orEmpty()
      val vide = if (surTrajet) R.string.aucune_station else R.string.aucun_proche
      courant.value = attente.copy(lieux = lieux, message = essai.raison ?: vide.takeIf { lieux.isEmpty() }, connexion = essai.connexion)
    }
  }

  fun toucher(lieu: Lieu) {
    val etat = courant.value
    when {
      etat is Etat.Recherche && etat.pour != null -> {
        virage.carnet.garder(etat.pour, lieu)
        Toast.makeText(virage, etat.pour.ajoute, Toast.LENGTH_SHORT).show()
        accueil()
      }
      etat is Etat.Proches && etat.surTrajet -> {
        tache?.cancel()
        courant.value = etat.copy(lieux = emptyList(), message = R.string.calcul)
        tache = viewModelScope.launch {
          val raison = virage.passerPar(lieu)
          courant.value = if (raison == null) Etat.Accueil else etat.copy(message = raison)
          if (raison == null) Toast.makeText(virage, virage.getString(R.string.etape_ajoutee, lieu.nom), Toast.LENGTH_LONG).show()
        }
      }
      else -> aller(lieu)
    }
  }

  fun aller(arrivee: Lieu) {
    tache?.cancel()
    courant.value = Etat.Choix(arrivee)
    tache = viewModelScope.launch {
      val essai = virage.trajets(virage.vers(arrivee))
      val trajets = essai.valeur.orEmpty()
      courant.value = Etat.Choix(arrivee, trajets, meilleur(trajets), essai.raison, essai.connexion)
    }
  }

  fun reprendre(route: EnRoute) {
    tache?.cancel()
    courant.value = Etat.Choix(route.arrivee)
    tache = viewModelScope.launch {
      val essai = virage.reprendre(route)
      courant.value = if (essai.valeur != null) Etat.Accueil else Etat.Choix(route.arrivee, message = essai.raison, connexion = essai.connexion)
    }
  }

  fun viser(latitude: Double, longitude: Double) {
    tache?.cancel()
    val point = virage.pointSurLaCarte(latitude, longitude)
    courant.value = Etat.Choix(point)
    tache = viewModelScope.launch { aller(virage.nommer(point)) }
  }

  fun ouvrir(demande: Demande) {
    when (demande) {
      is Demande.Point -> demande.lieu.run { if (nom.isEmpty()) viser(latitude, longitude) else aller(this) }
      is Demande.Texte -> {
        tache?.cancel()
        courant.value = Etat.Recherche(attente = true)
        tache = viewModelScope.launch { chercher(demande.texte, if (virage.positionAutorisee()) virage.positionFraiche() else null) }
      }
    }
  }

  fun choisir(indice: Int) {
    (courant.value as? Etat.Choix)?.let { courant.value = it.copy(choisi = indice) }
  }

  fun connecter(retour: Uri) {
    val avant = courant.value
    tache?.cancel()
    tache = viewModelScope.launch {
      val essai = tenter { virage.session.terminerConnexion(retour) }
      val connecte = essai.valeur == true
      if (!virage.session.connecte.value) Toast.makeText(virage, essai.raison ?: R.string.connexion_echouee, Toast.LENGTH_LONG).show()
      when {
        avant is Etat.Choix && connecte -> aller(avant.arrivee)
        avant is Etat.Choix -> courant.value = avant.copy(message = R.string.connexion_echouee, connexion = true)
        avant is Etat.Recherche && avant.panne != null && connecte -> chercher(cherche, ici())
        avant is Etat.Proches && connecte -> montrer(avant.genre, avant.essence, avant.surTrajet)
        avant is Etat.Proches -> courant.value = avant.copy(message = R.string.connexion_echouee, connexion = true)
      }
    }
  }
}
