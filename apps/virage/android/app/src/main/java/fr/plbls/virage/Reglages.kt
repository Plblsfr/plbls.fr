package fr.plbls.virage

import android.content.Context
import android.net.Uri
import androidx.core.content.edit
import java.io.File
import java.io.IOException

private const val ESSENCE = "essence"
private const val FORME = "fleche_forme"
private const val TEINTE = "fleche_teinte"

enum class Reglage(val titre: Int, val detail: Int, val defaut: Boolean) {
  VITESSE(R.string.montrer_vitesse, R.string.montrer_vitesse_detail, true),
  LIMITATION(R.string.montrer_limitation, R.string.montrer_limitation_detail, true),
  SANS_DESTINATION(R.string.sans_destination, R.string.sans_destination_detail, true),
  DIRE_EXCES(R.string.dire_exces, R.string.dire_exces_detail, true),
  GRANDS_NOMS(R.string.grands_noms, R.string.grands_noms_detail, false),
  NOM_RUE(R.string.nom_rue, R.string.nom_rue_detail, false),
  EVITER_PEAGES(R.string.eviter_peages, R.string.eviter_peages_detail, false),
  EVITER_AUTOROUTES(R.string.eviter_autoroutes, R.string.eviter_autoroutes_detail, false),
  EVITER_FERRIES(R.string.eviter_ferries, R.string.eviter_ferries_detail, false),
}

val CONDUITE = listOf(Reglage.VITESSE, Reglage.LIMITATION, Reglage.SANS_DESTINATION, Reglage.DIRE_EXCES, Reglage.GRANDS_NOMS, Reglage.NOM_RUE)
val PREFERENCES = listOf(Reglage.EVITER_PEAGES, Reglage.EVITER_AUTOROUTES, Reglage.EVITER_FERRIES)

class Reglages(private val contexte: Context) {
  private val memoire = contexte.getSharedPreferences("reglages", Context.MODE_PRIVATE)
  val image = File(contexte.filesDir, "fleche.png")

  operator fun get(reglage: Reglage) = memoire.getBoolean(reglage.name, reglage.defaut)

  operator fun set(reglage: Reglage, valeur: Boolean) = memoire.edit { putBoolean(reglage.name, valeur) }

  var essence: Essence
    get() = Essence.entries.find { it.name == memoire.getString(ESSENCE, null) } ?: Essence.E10
    set(valeur) = memoire.edit { putString(ESSENCE, valeur.name) }

  var fleche: Fleche
    get() {
      val forme = Forme.entries.find { it.name == memoire.getString(FORME, null) } ?: Forme.FLECHE
      val teinte = Teinte.entries.find { it.name == memoire.getString(TEINTE, null) } ?: Teinte.ROSE
      return Fleche(forme, teinte, if (forme == Forme.IMAGE) image.lastModified() else 0)
    }
    set(valeur) = memoire.edit {
      putString(FORME, valeur.forme.name)
      putString(TEINTE, valeur.teinte.name)
    }

  @Throws(IOException::class)
  fun importer(adresse: Uri) {
    val nouvelle = File(contexte.cacheDir, image.name)
    lireImage(contexte, adresse, nouvelle)
    if (!nouvelle.renameTo(image)) throw IOException("image non enregistrée")
    fleche = fleche.copy(forme = Forme.IMAGE)
  }
}

fun Virage.cadranVisible() = (reglages[Reglage.VITESSE] || reglages[Reglage.LIMITATION]) &&
  (enRoute.value != null || reglages[Reglage.SANS_DESTINATION])

fun Virage.rueVisible() = rue.value.takeIf { reglages[Reglage.NOM_RUE] }.orEmpty()

fun Virage.vers(arrivee: Lieu, trajet: Trajet? = null) = EnRoute(
  arrivee, trajet,
  eviterPeages = reglages[Reglage.EVITER_PEAGES] || trajet?.sansPeage == true,
  eviterAutoroutes = reglages[Reglage.EVITER_AUTOROUTES],
  eviterFerries = reglages[Reglage.EVITER_FERRIES],
)
