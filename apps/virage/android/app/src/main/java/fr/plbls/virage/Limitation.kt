package fr.plbls.virage

import android.location.Location
import android.os.SystemClock
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.maplibre.geojson.Point

val LIMITES_KMH = 5..130
private const val EXCES_KMH = 5
private const val EXCES_AVANT_VOIX = 4
private const val COULOIR_M = 35.0
private const val ANGLE_MAX = 60.0
private const val SUIVIES = 8
private const val ECART_MIN_M = 15.0
private const val SAUT_M = 300.0
private const val RELECTURE_MS = 5_000L
private const val PLUIE_MS = 5 * 60_000L
private const val PLUIE_OUBLI_MS = 30 * 60_000L

data class Limite(val kmh: Int?, val doubleSens: Boolean = false) {
  val sousLaPluie
    get() = when {
      kmh == 130 -> 110
      kmh == 110 -> 100
      kmh == 90 && doubleSens -> 80
      else -> kmh
    }
}

data class Ici(val limite: Limite, val rue: String)

enum class Motif(val titre: Int, val voix: String) {
  TEMPORAIRE(R.string.limite_temporaire, ", limitation temporaire"),
  PLUIE(R.string.limite_pluie, " sous la pluie"),
}

data class Vitesse(val limite: Int?, val motif: Motif? = null, val exces: Boolean = false)

fun retenir(limite: Limite?, temporaire: Int?, pluie: Boolean): Vitesse {
  val normale = if (pluie) limite?.sousLaPluie else limite?.kmh
  return when {
    temporaire != null && temporaire < (normale ?: Int.MAX_VALUE) -> Vitesse(temporaire, Motif.TEMPORAIRE)
    else -> Vitesse(normale, Motif.PLUIE.takeIf { normale != limite?.kmh })
  }
}

class Compteur {
  private var exces = 0
  private var dite: Int? = null

  fun avancer(vitesse: Vitesse, kmh: Double, douteuse: Boolean = false): Pair<Vitesse, String?> {
    val limite = vitesse.limite
    if (limite == null || kmh <= limite) dite = null
    exces = if (limite != null && kmh > limite + EXCES_KMH) exces + 1 else 0
    if (exces < EXCES_AVANT_VOIX || limite == dite || douteuse) return vitesse.copy(exces = exces > 0) to null
    dite = limite
    return vitesse.copy(exces = true) to "Vitesse limitée à $limite${vitesse.motif?.voix.orEmpty()}"
  }
}

class Sillage {
  private val points = ArrayDeque<Point>()
  val suivies get() = points.toList()

  fun ajouter(point: Point): List<Point>? {
    val pas = points.lastOrNull()?.let { ecart(it, point) } ?: Double.MAX_VALUE
    if (pas < ECART_MIN_M) return null
    if (pas > SAUT_M) points.clear()
    points += point
    if (points.size > SUIVIES) points.removeFirst()
    return suivies
  }

  fun vider() = points.clear()
}

fun limitationIci(alertes: List<Alerte>, ici: Point, cap: Double): Int? = alertes.filter { alerte ->
  if (alerte.kmh == null || alerte.points.size < 2 || !cadre(alerte.points, 0.001).contient(ici)) return@filter false
  val ligne = Ligne(alerte.points)
  val (ecart, lieu) = ligne.projeter(ici.latitude(), ici.longitude(), 0.0, ligne.longueur, ligne.longueur)
  val angle = ecartDeCap(cap, ligne.cap(lieu))
  ecart <= COULOIR_M && (angle <= ANGLE_MAX || alerte.cap == null && angle >= 180 - ANGLE_MAX)
}.mapNotNull(Alerte::kmh).minOrNull()

fun demanderPluie(session: Session, position: Location): Boolean? {
  fun arrondi(degres: Double) = String.format(Locale.ROOT, "%.1f", degres)
  val reponse = lireEscale(session, "meteo?" + formulaire("lat" to arrondi(position.latitude), "lon" to arrondi(position.longitude)))
  return if (reponse.isNull("pluie")) null else reponse.getBoolean("pluie")
}

suspend fun Virage.limiter(voix: Voix) = coroutineScope {
  var pluie = false
  launch { suivreLaPluie { pluie = it } }
  val compteur = Compteur()
  val sillage = Sillage()
  var ici: Ici? = null
  var lecture = 0L
  positions.conflate().collect { position ->
    val point = Point.fromLngLat(position.longitude, position.latitude)
    val guide = guidage.value?.takeUnless(Guidage::horsRoute)
    if (guide != null) {
      sillage.vider()
      ici = null
    } else {
      val suivies = sillage.ajouter(point) ?: sillage.suivies.takeIf { ici == null && SystemClock.elapsedRealtime() - lecture > RELECTURE_MS }
      if (suivies != null) {
        lecture = SystemClock.elapsedRealtime()
        ici = withContext(Dispatchers.IO) { secours.ici(suivies) }
      }
    }
    val temporaire = limitationIci(bulletin.value?.alertes.orEmpty(), point, position.bearing.toDouble())
    val retenue = retenir(if (guide != null) guide.limite else ici?.limite, temporaire, pluie)
    val (etat, texte) = compteur.avancer(retenue, if (position.estimee) 0.0 else position.speed * 3.6, douteuse = guide?.bretelle == true)
    vitesse.value = etat
    rue.value = if (guide != null) guide.rue else ici?.rue.orEmpty()
    texte?.takeIf { reglages[Reglage.DIRE_EXCES] }?.let(voix::dire)
  }
}

private suspend fun Virage.suivreLaPluie(noter: (Boolean) -> Unit) {
  var recue = 0L
  while (true) {
    val position = positions.first()
    val pluie = tenter { demanderPluie(session, position) }.valeur
    if (pluie != null) {
      recue = System.currentTimeMillis()
      noter(pluie)
    } else if (System.currentTimeMillis() - recue > PLUIE_OUBLI_MS) {
      noter(false)
    }
    delay(PLUIE_MS)
  }
}
