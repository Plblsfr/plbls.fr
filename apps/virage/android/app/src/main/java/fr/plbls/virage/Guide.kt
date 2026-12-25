package fr.plbls.virage

import java.util.Locale
import kotlin.math.max
import kotlin.math.roundToInt
import org.maplibre.geojson.Point

const val RETOUR_M = 50.0
const val AVANCE_M = 1500.0
private const val ECART_M = 45.0
private const val ECART_TOURNE_M = 20.0
private const val ANGLE_TOURNE = 60.0
private const val ECARTS_AVANT_RECALCUL = 2
private const val CONTRESENS_AVANT_RECALCUL = 3
private const val ARRIVEE_M = 30.0
private const val ARRIVEE_ARRET_M = 100.0
private const val ARRET_MS = 2 * 60_000L
private const val GAREE_M = 300.0
private const val GAREE_MS = 5 * 60_000L
const val ARRET_VITESSE = 1.0
private const val RECUL_M = 30.0
private val BRETELLES = 17..24
private val ARRIVEES = 4..6
private const val BRETELLE_M = 300.0
private const val ECART_BRETELLE_M = 20.0
private const val ELOIGNEMENT_M = 1.0
private const val SORTIE_ROND_M = 25.0
const val IMPRECIS_M = 50.0
private const val MINUTE_MS = 60_000L
private const val ENTREE_ROND = 26
private const val SORTIE_ROND = 27
private const val ABORDS_M = 30.0
private const val ANGLE_MIN = 45
private const val VOIES_M = 400
private const val VOIES_BRETELLE_M = 2000
private const val PAS_CAP = 15
private const val TOUR = 360

data class Voie(val directions: Int, val prise: Int)

data class Manoeuvre(
  val type: Int,
  val debut: Int,
  val dureeS: Double,
  val sortie: Int,
  val nom: String,
  val texte: String,
  val alerte: String,
  val avant: String,
  val apres: String,
  val rue: String = "",
  val angle: Int? = null,
  val numero: String = "",
  val voies: List<Voie> = emptyList(),
)

data class Passage(val metres: Double, val heure: Long)

data class Guidage(
  val prochaine: Manoeuvre,
  val suivante: Manoeuvre?,
  val distanceM: Int,
  val resteM: Int,
  val resteS: Int,
  val heure: Long,
  val horsRoute: Boolean,
  val arrive: Boolean,
  val limite: Limite? = null,
  val rue: String = "",
  val bretelle: Boolean = false,
  val rejoindre: Boolean = false,
  val etape: Passage? = null,
  val versLaRoute: Int? = null,
) {
  val suit get() = !horsRoute && !arrive
  val voies get() = prochaine.voies.takeIf {
    suit && distanceM <= if (prochaine.type in BRETELLES) VOIES_BRETELLE_M else VOIES_M
  }.orEmpty()
}

data class Consigne(val texte: String, val urgente: Boolean, val redire: () -> String?)

class Guide(private val trajet: Trajet) {
  val ligne = Ligne(trajet.trace)
  private val manoeuvres = trajet.manoeuvres
  private val limites = trajet.limites.map { (debut, limite) -> ligne.cumul[debut] to limite }
  private val departs = manoeuvres.map { ligne.cumul[it.debut] }
  var parcouru = 0.0
    private set
  private var ecarts = 0
  private var dernierEcart = 0.0
  private var contresens = 0
  private var limite: Limite? = null
  private var vue: Long? = null
  private var arret: Long? = null
  private var prochaine = 0
  private var annonce = Double.MAX_VALUE

  val surLeTrajet get() = ecarts == 0 && contresens == 0
  private val horsRoute get() = ecarts >= ECARTS_AVANT_RECALCUL || contresens >= CONTRESENS_AVANT_RECALCUL

  fun avancer(latitude: Double, longitude: Double, precision: Double, vitesse: Double, maintenant: Long, cap: Int? = null): Pair<Guidage, Consigne?> {
    val imprecise = precision > IMPRECIS_M
    val sens = cap.takeUnless { imprecise }
    var (ecart, lieu) = ligne.projeter(latitude, longitude, parcouru - RETOUR_M, parcouru + AVANCE_M, parcouru, sens)
    if (!suit(ecart, lieu, precision, sens)) {
      val partout = ligne.projeter(latitude, longitude, 0.0, ligne.longueur, parcouru, sens)
      ecart = partout.first
      lieu = partout.second
    }
    if (suit(ecart, lieu, precision, sens)) {
      ecarts = 0
      contresens = if (ligne.aContresens(lieu, sens)) contresens + 1 else 0
      parcouru = if (imprecise) lieu.coerceIn(parcouru, parcouru + vitesse * secondesDepuis(vue, maintenant)) else lieu
      vue = maintenant
    } else {
      ecarts++
    }
    dernierEcart = ecart
    val (guidage, consigne) = situer(vitesse, maintenant)
    return guidage.copy(versLaRoute = if (horsRoute) cap?.let { versLaRoute(latitude, longitude, ecart, lieu, it) } else null) to consigne
  }

  private fun versLaRoute(latitude: Double, longitude: Double, ecart: Double, lieu: Double, cap: Int): Int {
    val vise = if (ecart < ECART_M) ligne.cap(lieu) else Point.fromLngLat(longitude, latitude).capVers(ligne.point(lieu))
    return ((vise - cap) / PAS_CAP).roundToInt().mod(TOUR / PAS_CAP) * PAS_CAP
  }

  fun estimer(vitesse: Double, maintenant: Long): Pair<Guidage, Consigne?> {
    if (surLeTrajet) {
      val devant = (parcouru + vitesse * secondesDepuis(vue, maintenant)).coerceAtMost(ligne.longueur - ARRIVEE_ARRET_M)
      parcouru = max(parcouru, devant)
      vue = maintenant
    }
    val (guidage, consigne) = situer(vitesse, maintenant)
    return guidage.copy(arrive = false) to consigne.takeIf { vitesse > 0 }
  }

  private fun situer(vitesse: Double, maintenant: Long): Pair<Guidage, Consigne?> {
    arret = if (vitesse < ARRET_VITESSE) arret ?: maintenant else null
    val rang = rang(vitesse)
    val distance = (departs[rang] - parcouru).coerceAtLeast(0.0)
    val reste = ligne.longueur - parcouru
    val gare = reste < GAREE_M && secondesDepuis(arret, maintenant) * 1000 >= if (reste < ARRIVEE_ARRET_M) ARRET_MS else GAREE_MS
    val arrive = !horsRoute && (reste < ARRIVEE_M || gare)
    val voix = when {
      !surLeTrajet -> null
      rang != prochaine -> franchir(rang, vitesse) ?: annoncer(rang, distance, vitesse, arrive)
      else -> annoncer(rang, distance, vitesse, arrive)
    }
    if (ecarts == 0) limite = limites.lastOrNull { it.first <= parcouru }?.second
    val secondes = resteS(rang, distance)
    fun heure(reste: Int) = (maintenant + reste * 1000L) / MINUTE_MS * MINUTE_MS
    val etape = (rang until manoeuvres.lastIndex).firstOrNull { manoeuvres[it].type in ARRIVEES }
    return Guidage(
      manoeuvres[rang], manoeuvres.getOrNull(rang + if (sortDuRond(rang + 1)) 2 else 1), arrondir(distance), arrondir(reste), secondes,
      heure(secondes), horsRoute, arrive, limite,
      manoeuvres[(rang - 1).coerceAtLeast(0)].rue, bretelle = surBretelle(parcouru),
      etape = etape?.let { Passage(departs[it], heure(secondes - manoeuvres.drop(it).sumOf(Manoeuvre::dureeS).roundToInt())) },
    ) to voix
  }

  private fun secondesDepuis(debut: Long?, maintenant: Long) = if (debut == null) 0.0 else (maintenant - debut).coerceAtLeast(0) / 1000.0

  private fun suit(ecart: Double, lieu: Double, precision: Double, cap: Int?): Boolean {
    val seSepare = surBretelle(lieu) && ecart > max(ECART_BRETELLE_M, 2 * precision) && ecart > dernierEcart + ELOIGNEMENT_M
    return !seSepare && ecart <= ligne.tolerance(lieu, precision, cap)
  }

  private fun surBretelle(lieu: Double): Boolean {
    val derniere = departs.indexOfLast { it <= lieu }
    return derniere >= 0 && manoeuvres[derniere].type in BRETELLES && lieu - departs[derniere] < BRETELLE_M
  }

  private fun rang(vitesse: Double): Int {
    val rang = departs.indexOfFirst { it > parcouru }.let { if (it < 0) manoeuvres.lastIndex else it }
    val tremble = when {
      prochaine == 0 -> false
      rang < prochaine -> parcouru > departs[prochaine - 1] - RECUL_M
      rang > prochaine -> vitesse < ARRET_VITESSE && parcouru < departs[prochaine] + RECUL_M
      else -> false
    }
    return if (tremble) prochaine else rang
  }

  private fun sortDuRond(rang: Int) = manoeuvres.getOrNull(rang)?.type == SORTIE_ROND && manoeuvres[rang - 1].type == ENTREE_ROND

  private fun franchir(rang: Int, vitesse: Double): Consigne? {
    val franchie = manoeuvres[(rang - 1).coerceAtLeast(0)]
    val depart = prochaine == 0
    prochaine = rang
    annonce = Double.MAX_VALUE
    val texte = if (depart && rang == 1) franchie.avant else franchie.apres
    return consigne(rang, urgente = false) { distance -> texte.takeIf { it.isNotEmpty() && distance > 1.3 * seuils(vitesse).first() } }
  }

  private fun consigne(rang: Int, urgente: Boolean, dire: (Double) -> String?): Consigne? {
    fun texte() = dire((departs[rang] - parcouru).coerceAtLeast(0.0))
    return texte()?.let { Consigne(it, urgente) { if (horsRoute || prochaine != rang) null else texte() } }
  }

  private fun annoncer(rang: Int, distance: Double, vitesse: Double, arrive: Boolean): Consigne? {
    val manoeuvre = manoeuvres[rang]
    val derniere = rang == manoeuvres.lastIndex
    val sortie = sortDuRond(rang)
    if (sortie && departs[rang] - departs[rang - 1] < 2 * SORTIE_ROND_M) return null
    val proche = if (derniere) ARRIVEE_M else if (sortie) SORTIE_ROND_M else max(ECART_M, vitesse * 7)
    if (arrive || distance <= proche) {
      if (annonce == 0.0) return null
      annonce = 0.0
      return consigne(rang, urgente = true) { manoeuvre.avant.ifEmpty { manoeuvre.texte } }
    }
    if (sortie) return null
    val seuil = seuils(vitesse).lastOrNull { distance <= it } ?: return null
    if (seuil >= annonce || distance < 1.8 * proche) return null
    annonce = seuil
    val alerte = manoeuvre.alerte.ifEmpty { manoeuvre.texte }
    return consigne(rang, urgente = false) { reste ->
      if (reste < 1.8 * proche) null else "Dans ${distanceParlee(reste)}, ${alerte.replaceFirstChar(Char::lowercase)}"
    }
  }

  private fun seuils(vitesse: Double) = when {
    vitesse >= 22 -> listOf(2000.0, 700.0)
    vitesse >= 13 -> listOf(800.0)
    else -> listOf(300.0)
  }

  private fun resteS(rang: Int, distance: Double): Int {
    val ensuite = manoeuvres.drop(rang).sumOf(Manoeuvre::dureeS)
    if (rang == 0) return ensuite.roundToInt()
    val longueur = departs[rang] - departs[rang - 1]
    return (ensuite + if (longueur > 0) manoeuvres[rang - 1].dureeS * distance / longueur else 0.0).roundToInt()
  }
}

fun decrire(manoeuvres: List<Manoeuvre>, trace: List<Point>) =
  decrireRonds(manoeuvres, trace).mapIndexed { i, m -> if (m.type in ARRIVEES) decrireArrivee(m, etape = i < manoeuvres.lastIndex) else m }

private fun decrireArrivee(manoeuvre: Manoeuvre, etape: Boolean): Manoeuvre {
  val cote = when (manoeuvre.type) {
    5 -> " à droite"
    6 -> " à gauche"
    else -> ""
  }
  val lieu = if (etape) "ton étape" else "destination"
  val fin = "à $lieu${if (cote.isEmpty()) "" else ",$cote"}."
  return manoeuvre.copy(nom = (if (etape) "Étape" else "Arrivée") + cote, texte = "Tu es $fin", avant = "Tu es $fin", alerte = "Tu seras $fin", apres = "")
}

fun decrireRonds(manoeuvres: List<Manoeuvre>, trace: List<Point>): List<Manoeuvre> {
  if (manoeuvres.none { it.type == ENTREE_ROND }) return manoeuvres
  val ligne = Ligne(trace)
  val decrites = manoeuvres.toMutableList()
  manoeuvres.zipWithNext().forEachIndexed { i, (entree, sortie) ->
    if (entree.type != ENTREE_ROND || sortie.type != SORTIE_ROND || entree.sortie == 0) return@forEachIndexed
    val angle = angleDeSortie(ligne, ligne.cumul[entree.debut], ligne.cumul[sortie.debut])
    val nom = sortie.nom.takeIf { it != sortie.texte }.orEmpty()
    decrites[i] = entree.copy(nom = nom, angle = angle)
    decrites[i + 1] = sortie.copy(nom = nom, angle = angle, sortie = entree.sortie)
  }
  return decrites
}

private fun angleDeSortie(ligne: Ligne, entree: Double, sortie: Double): Int? {
  if (entree < ABORDS_M || ligne.longueur - sortie < ABORDS_M) return null
  val angle = (180 - ligne.cap(sortie + ABORDS_M) + ligne.cap(entree - ABORDS_M)).mod(360.0).roundToInt()
  val tourComplet = sortie - entree > 2 * ecart(ligne.point(entree), ligne.point(sortie))
  return if (angle in ANGLE_MIN..360 - ANGLE_MIN) angle else if (tourComplet) 360 else ANGLE_MIN
}

fun Ligne.tolerance(lieu: Double, precision: Double, cap: Int?): Double {
  val tourne = cap != null && ecartDeCap(cap.toDouble(), cap(lieu)) > ANGLE_TOURNE
  return if (tourne) max(ECART_TOURNE_M, precision) else max(ECART_M, 2 * precision)
}

private fun arrondir(metres: Double, fin: Int = 300): Int {
  val pas = if (metres >= 1000) 100 else if (metres >= fin) 50 else 10
  return (metres / pas).roundToInt() * pas
}

fun distanceParlee(metres: Double): String {
  val ronde = arrondir(metres, 100)
  if (ronde < 1000) return "$ronde mètres"
  val nombre = String.format(Locale.FRANCE, "%.1f", ronde / 1000.0).removeSuffix(",0")
  return "$nombre kilomètre${if (ronde >= 2000) "s" else ""}"
}
