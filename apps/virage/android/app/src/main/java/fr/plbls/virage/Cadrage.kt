package fr.plbls.virage

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.sin

const val ZOOM_GUIDE = 16.5
const val INCLINAISON = 50.0
private const val ZOOM_LOIN = 15.0
private const val PAS_ZOOM = 0.25
private const val BAS_VOITURE = 0.22
private const val BORD_VOITURE = 0.2
private const val BORD_SUITE = 0.2
private const val BORD_HAUT = 0.06
private const val DISTANCE_CAMERA = 1.5
private const val PIXELS_DU_MONDE = 512.0
private const val SUITE_MIN_M = 500.0
private const val SUITE_MAX_M = 900.0
private const val SUITE_S = 22
private const val ECART_SUITE_M = 75.0
private const val APRES_M = 100.0
private const val PAS_SUITE_M = 20
private const val ECART_VISIBLE = 0.05

data class Zone(val gauche: Int, val haut: Int, val droite: Int, val bas: Int)

data class Vue(val zoom: Double, val x: Double, val y: Double) {
  fun differe(autre: Vue?, largeur: Int) = autre == null || zoom != autre.zoom || y != autre.y || abs(x - autre.x) > ECART_VISIBLE * largeur

  fun marges(largeur: Int, hauteur: Int) = doubleArrayOf(
    max(0.0, 2 * x - largeur), max(0.0, 2 * y - hauteur), max(0.0, largeur - 2 * x), max(0.0, hauteur - 2 * y),
  )
}

class Horizon {
  private var metres = SUITE_MIN_M

  fun voir(vitesse: Double): Double {
    val vise = (vitesse * SUITE_S).coerceIn(SUITE_MIN_M, SUITE_MAX_M)
    if (abs(vise - metres) > ECART_SUITE_M) metres = vise
    return metres
  }
}

fun suite(ligne: Ligne, parcouru: Double, distanceM: Int, horizonM: Double): List<Pair<Double, Double>> {
  val depart = ligne.point(parcouru)
  val cap = ligne.cap(parcouru) * PI / 180
  val est = cos(depart.latitude() * PI / 180) * METRES_PAR_DEGRE
  return (0..(distanceM + APRES_M).coerceAtMost(horizonM).toInt() step PAS_SUITE_M).map {
    val point = ligne.point((parcouru + it).coerceAtMost(ligne.longueur))
    val x = (point.longitude() - depart.longitude()) * est
    val y = (point.latitude() - depart.latitude()) * METRES_PAR_DEGRE
    x * cos(cap) - y * sin(cap) to x * sin(cap) + y * cos(cap)
  }
}

fun cadrer(suite: List<Pair<Double, Double>>, zone: Zone, hauteur: Int, latitude: Double, densite: Float): Vue {
  val y = zone.bas - BAS_VOITURE * (zone.bas - zone.haut)
  val bord = BORD_SUITE * (zone.droite - zone.gauche)
  val bordVoiture = BORD_VOITURE * (zone.droite - zone.gauche)
  val camera = DISTANCE_CAMERA * hauteur
  val pente = INCLINAISON * PI / 180
  var vue = Vue(ZOOM_GUIDE, 0.0, y)
  while (true) {
    val echelle = 2.0.pow(vue.zoom) * PIXELS_DU_MONDE * densite / (360 * METRES_PAR_DEGRE * cos(latitude * PI / 180))
    val points = suite.filter { it.second * echelle * sin(pente) > -camera / 2 }.map { (droite, devant) ->
      val recul = camera / (camera + devant * echelle * sin(pente))
      droite * echelle * recul to devant * echelle * cos(pente) * recul
    }
    val gauche = max(zone.gauche + bordVoiture, zone.gauche + bord - (points.minOfOrNull { it.first } ?: 0.0))
    val droite = minOf(zone.droite - bordVoiture, zone.droite - bord - (points.maxOfOrNull { it.first } ?: 0.0))
    val tient = gauche <= droite && points.all { it.second <= y - zone.haut - BORD_HAUT * hauteur }
    if (tient || vue.zoom <= ZOOM_LOIN) {
      val centre = (zone.gauche + zone.droite) / 2.0
      val x = if (gauche <= droite) centre.coerceIn(gauche, droite) else ((gauche + droite) / 2).coerceIn(zone.gauche + bordVoiture, zone.droite - bordVoiture)
      return vue.copy(x = x)
    }
    vue = vue.copy(zoom = vue.zoom - PAS_ZOOM)
  }
}
