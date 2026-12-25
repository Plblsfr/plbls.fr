package fr.plbls.virage

import android.content.Context
import android.net.Uri
import androidx.core.content.edit
import java.io.File
import java.io.IOException

private const val APPARENCE = "apparence"
private const val ESSENCE = "essence"
private const val CONSOMMATION = "consommation"
private const val FORME = "fleche_forme"
private const val TEINTE = "fleche_teinte"
private const val TAILLE = "fleche_taille"
private const val CONTOUR = "fleche_contour"
private const val QUARTS = "fleche_quarts"
private const val POSITION_DEMANDEE = "position_demandee"

enum class Reglage(val titre: Int, val detail: Int, val defaut: Boolean) {
  VITESSE(R.string.montrer_vitesse, R.string.montrer_vitesse_detail, true),
  LIMITATION(R.string.montrer_limitation, R.string.montrer_limitation_detail, true),
  SANS_DESTINATION(R.string.sans_destination, R.string.sans_destination_detail, true),
  DIRE_EXCES(R.string.dire_exces, R.string.dire_exces_detail, true),
  GRANDS_NOMS(R.string.grands_noms, R.string.grands_noms_detail, false),
  NOM_RUE(R.string.nom_rue, R.string.nom_rue_detail, false),
  WIFI_SEUL(R.string.wifi_seul, R.string.wifi_seul_detail, false),
  JOURNAL_POSITIONS(R.string.journal_positions, R.string.journal_positions_detail, false),
  MUSIQUE(R.string.montrer_musique, R.string.montrer_musique_detail, false),
  EVITER_PEAGES(R.string.eviter_peages, R.string.eviter_peages_detail, false),
  EVITER_AUTOROUTES(R.string.eviter_autoroutes, R.string.eviter_autoroutes_detail, false),
  EVITER_FERRIES(R.string.eviter_ferries, R.string.eviter_ferries_detail, false),
  STATISTIQUES(R.string.stats_accord, R.string.stats_accord_detail, false),
}

val CONDUITE = listOf(
  Reglage.VITESSE, Reglage.LIMITATION, Reglage.SANS_DESTINATION, Reglage.DIRE_EXCES, Reglage.GRANDS_NOMS, Reglage.NOM_RUE, Reglage.WIFI_SEUL,
)
val PREFERENCES = listOf(Reglage.EVITER_PEAGES, Reglage.EVITER_AUTOROUTES, Reglage.EVITER_FERRIES)

class Reglages(private val contexte: Context) {
  private val memoire = contexte.getSharedPreferences("reglages", Context.MODE_PRIVATE)
  val image = File(contexte.filesDir, "fleche.png")
  val modele = File(contexte.filesDir, "fleche.glb")

  operator fun get(reglage: Reglage) = memoire.getBoolean(reglage.name, reglage.defaut)

  operator fun set(reglage: Reglage, valeur: Boolean) = memoire.edit { putBoolean(reglage.name, valeur) }

  var apparence: Apparence
    get() = choix(APPARENCE, Apparence.AUTOMATIQUE)
    set(valeur) = memoire.edit { putString(APPARENCE, valeur.name) }

  var essence: Essence
    get() = Essence.entries.find { it.name == memoire.getString(ESSENCE, null) } ?: Essence.E10
    set(valeur) = memoire.edit { putString(ESSENCE, valeur.name) }

  var consommation: Double?
    get() = memoire.getString(CONSOMMATION, null)?.let(::lireConso)
    set(valeur) = memoire.edit { putString(CONSOMMATION, valeur?.toString()) }

  var positionDemandee: Boolean
    get() = memoire.getBoolean(POSITION_DEMANDEE, false)
    set(valeur) = memoire.edit { putBoolean(POSITION_DEMANDEE, valeur) }

  var fleche: Fleche
    get() {
      val forme = choix(FORME, Forme.FLECHE)
      return Fleche(
        forme,
        choix(TEINTE, Teinte.ROSE),
        choix(TAILLE, Taille.MOYENNE),
        choix(CONTOUR, Contour.FIN),
        memoire.getInt(QUARTS, 0),
        fichier(forme),
      )
    }
    set(valeur) = memoire.edit {
      putString(FORME, valeur.forme.name)
      putString(TEINTE, valeur.teinte.name)
      putString(TAILLE, valeur.taille.name)
      putString(CONTOUR, valeur.contour.name)
      putInt(QUARTS, valeur.quarts)
    }

  fun fichier(forme: Forme) = when (forme) {
    Forme.IMAGE -> image.lastModified()
    Forme.MODELE -> modele.lastModified()
    else -> 0
  }

  private inline fun <reified T : Enum<T>> choix(cle: String, defaut: T) =
    enumValues<T>().find { it.name == memoire.getString(cle, null) } ?: defaut

  @Throws(IOException::class)
  fun importer(adresse: Uri, forme: Forme) {
    val cible = if (forme == Forme.MODELE) modele else image
    val nouveau = File(contexte.cacheDir, cible.name)
    if (forme == Forme.MODELE) copierModele(contexte, adresse, nouveau) else lireImage(contexte, adresse, nouveau)
    if (!nouveau.renameTo(cible)) throw IOException("fichier non enregistré")
    fleche = fleche.copy(forme = forme, quarts = 0)
  }
}

fun Virage.cadranVisible() = gpsPerdu.value || alertesPerdues() != null || enRoute.value != null && alertesReduites() != null || proche.value?.run { zone && signalee } == true || (reglages[Reglage.VITESSE] || reglages[Reglage.LIMITATION]) &&
  (enRoute.value != null || reglages[Reglage.SANS_DESTINATION])

fun Virage.rueVisible() = rue.value.takeIf { reglages[Reglage.NOM_RUE] }.orEmpty()

fun Virage.vers(arrivee: Lieu, trajet: Trajet? = null) = EnRoute(
  arrivee, trajet,
  eviterPeages = reglages[Reglage.EVITER_PEAGES] || trajet?.sansPeage == true,
  eviterAutoroutes = reglages[Reglage.EVITER_AUTOROUTES],
  eviterFerries = reglages[Reglage.EVITER_FERRIES],
)
