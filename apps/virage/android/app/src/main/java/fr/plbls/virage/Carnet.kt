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

enum class Repere(val nom: Int, val demande: Int) {
  MAISON(R.string.maison, R.string.choisir_maison),
  TRAVAIL(R.string.travail, R.string.choisir_travail),
}

class Carnet(contexte: Context) {
  private val memoire = contexte.getSharedPreferences("carnet", Context.MODE_PRIVATE)
  private val liste = MutableStateFlow(relire(memoire.getString(DERNIERS, null)))
  val derniers: StateFlow<List<Lieu>> = liste.asStateFlow()

  fun lieu(repere: Repere): Lieu? = relire(memoire.getString(repere.name, null)).firstOrNull()

  fun garder(repere: Repere, lieu: Lieu) = memoire.edit { putString(repere.name, ecrireLieux(listOf(lieu))) }

  fun noter(lieu: Lieu) {
    if (Repere.entries.any { lieu(it)?.memeEndroit(lieu) == true }) return
    changer(ajouter(liste.value, lieu.copy(valeur = "", distanceM = null)))
  }

  fun oublier() = changer(emptyList())

  private fun changer(lieux: List<Lieu>) {
    liste.value = lieux
    memoire.edit { putString(DERNIERS, ecrireLieux(lieux)) }
  }
}

fun ajouter(lieux: List<Lieu>, lieu: Lieu) = (listOf(lieu) + lieux.filterNot(lieu::memeEndroit)).take(DERNIERS_MAX)

private fun Lieu.memeEndroit(autre: Lieu) = nom == autre.nom && detail == autre.detail

fun ecrireLieux(lieux: List<Lieu>): String = JSONArray(
  lieux.map { JSONObject().put("nom", it.nom).put("detail", it.detail).put("lat", it.latitude).put("lon", it.longitude) },
).toString()

fun relire(texte: String?): List<Lieu> = texte?.let(::JSONArray).objets().map {
  Lieu(it.getString("nom"), it.getString("detail"), it.getDouble("lat"), it.getDouble("lon"))
}
