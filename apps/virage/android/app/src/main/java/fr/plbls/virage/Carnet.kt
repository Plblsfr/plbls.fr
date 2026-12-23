package fr.plbls.virage

import android.content.Context
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject

private const val DERNIERS = "derniers"
private const val DERNIERS_MAX = 8

enum class Repere(val nom: Int, val liste: Int, val demande: Int, val ajouter: Int, val icone: Int) {
  MAISON(R.string.maison, R.string.maisons, R.string.choisir_maison, R.string.ajouter_maison, R.drawable.ic_maison),
  TRAVAIL(R.string.travail, R.string.travails, R.string.choisir_travail, R.string.ajouter_travail, R.drawable.ic_travail),
  FAVORI(R.string.favori, R.string.favoris, R.string.choisir_favori, R.string.ajouter_favori, R.drawable.ic_favori),
}

class Carnet(private val contexte: Context) {
  private val memoire = contexte.getSharedPreferences("carnet", Context.MODE_PRIVATE)
  private val liste = MutableStateFlow(relire(memoire.getString(DERNIERS, null)))
  val derniers: StateFlow<List<Lieu>> = liste.asStateFlow()

  fun lieux(repere: Repere): List<Lieu> = memoire.getString(cle(repere), null)?.let(::relire)
    ?: relire(memoire.getString(repere.name, null)).map { etiqueter(it, contexte.getString(repere.nom), emptyList()) }

  fun garder(repere: Repere, lieu: Lieu) {
    val lieux = lieux(repere)
    if (lieux.any(lieu::memeEndroit)) return
    ecrire(repere, lieux + if (repere == Repere.FAVORI) lieu else etiqueter(lieu, contexte.getString(repere.nom), lieux))
  }

  fun renommer(repere: Repere, lieu: Lieu, nom: String) = ecrire(repere, lieux(repere).map { if (it == lieu) it.copy(nom = nom) else it })

  fun retirer(repere: Repere, lieu: Lieu) = ecrire(repere, lieux(repere).filterNot(lieu::memeEndroit))

  fun favori(lieu: Lieu) = lieux(Repere.FAVORI).any(lieu::memeEndroit)

  private fun ecrire(repere: Repere, lieux: List<Lieu>) = memoire.edit { putString(cle(repere), ecrireLieux(lieux)) }

  private fun cle(repere: Repere) = "lieux_${repere.name}"

  fun noter(lieu: Lieu) {
    if (Repere.entries.flatMap(::lieux).any(lieu::memeEndroit)) return
    changer(ajouter(liste.value, lieu.copy(valeur = "", distanceM = null)))
  }

  fun oublier() = changer(emptyList())

  private fun changer(lieux: List<Lieu>) {
    liste.value = lieux
    memoire.edit { putString(DERNIERS, ecrireLieux(lieux)) }
  }
}

fun ajouter(lieux: List<Lieu>, lieu: Lieu) = (listOf(lieu) + lieux.filterNot(lieu::memeEndroit)).take(DERNIERS_MAX)

fun etiqueter(lieu: Lieu, nom: String, connus: List<Lieu>): Lieu {
  val libre = generateSequence(1) { it + 1 }.map { if (it == 1) nom else "$nom $it" }.first { essai -> connus.none { it.nom == essai } }
  return lieu.copy(nom = libre, detail = listOf(lieu.nom, lieu.detail).filter(String::isNotEmpty).joinToString(", "))
}

fun Lieu.memeEndroit(autre: Lieu) =
  latitude == autre.latitude && longitude == autre.longitude || nom == autre.nom && detail == autre.detail

fun ecrireLieux(lieux: List<Lieu>): String = JSONArray(
  lieux.map { JSONObject().put("nom", it.nom).put("detail", it.detail).put("lat", it.latitude).put("lon", it.longitude) },
).toString()

fun relire(texte: String?): List<Lieu> = texte?.let(::JSONArray).objets().map {
  Lieu(it.getString("nom"), it.getString("detail"), it.getDouble("lat"), it.getDouble("lon"))
}
