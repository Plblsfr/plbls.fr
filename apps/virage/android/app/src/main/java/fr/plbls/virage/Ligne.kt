package fr.plbls.virage

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin
import org.maplibre.geojson.Point

const val METRES_PAR_DEGRE = 6_371_008.8 * PI / 180
private const val PRUDENCE = 0.02
private const val MAUVAIS_SENS_M = 5.0
private const val ANGLE_CONTRESENS = 120.0

class Ligne(val points: List<Point>) {
  val cumul = DoubleArray(points.size).also { for (i in 1 until it.size) it[i] = it[i - 1] + ecart(points[i - 1], points[i]) }
  val longueur get() = cumul.last()

  fun projeter(latitude: Double, longitude: Double, de: Double, a: Double, depuis: Double, cap: Int? = null): Pair<Double, Double> {
    val ouest = cos(latitude * PI / 180) * METRES_PAR_DEGRE
    var note = Double.MAX_VALUE
    var retenu = Double.MAX_VALUE to depuis
    for (i in 1 until points.size) {
      if (cumul[i] < de) continue
      if (cumul[i - 1] > a) break
      val x = (points[i - 1].longitude() - longitude) * ouest
      val y = (points[i - 1].latitude() - latitude) * METRES_PAR_DEGRE
      val dx = (points[i].longitude() - longitude) * ouest - x
      val dy = (points[i].latitude() - latitude) * METRES_PAR_DEGRE - y
      val carre = dx * dx + dy * dy
      val part = if (carre > 0) (-(x * dx + y * dy) / carre).coerceIn(0.0, 1.0) else 0.0
      val ecart = hypot(x + part * dx, y + part * dy)
      val lieu = cumul[i - 1] + part * (cumul[i] - cumul[i - 1])
      val aRebours = cap != null && ecartDeCap(cap.toDouble(), atan2(dx, dy) * 180 / PI) > ANGLE_CONTRESENS
      val candidate = ecart + PRUDENCE * (lieu - depuis).coerceAtLeast(0.0) + if (aRebours) MAUVAIS_SENS_M else 0.0
      if (candidate < note) {
        note = candidate
        retenu = ecart to lieu
      }
    }
    return retenu
  }

  fun point(metres: Double): Point {
    val i = cumul.indexOfFirst { it >= metres }.let { if (it < 0) cumul.lastIndex else it.coerceAtLeast(1) }
    val part = if (cumul[i] > cumul[i - 1]) ((metres - cumul[i - 1]) / (cumul[i] - cumul[i - 1])).coerceIn(0.0, 1.0) else 0.0
    val (a, b) = points[i - 1] to points[i]
    return Point.fromLngLat(a.longitude() + part * (b.longitude() - a.longitude()), a.latitude() + part * (b.latitude() - a.latitude()))
  }

  fun entre(de: Double, a: Double): List<Point> = listOf(point(de)) + points.filterIndexed { i, _ -> cumul[i] > de && cumul[i] < a } + point(a)

  fun cap(metres: Double): Double {
    val a = point((metres - 25).coerceAtLeast(0.0))
    return a.capVers(point((metres + 25).coerceAtMost(longueur)))
  }
}

fun alleger(points: List<Point>, nombre: Int): List<Point> {
  val pas = (points.size + nombre - 1) / nombre
  return points.filterIndexed { i, _ -> i % pas == 0 || i == points.lastIndex }
}

fun Point.capVers(autre: Point): Double {
  val est = (autre.longitude() - longitude()) * cos(latitude() * PI / 180)
  return (atan2(est, autre.latitude() - latitude()) * 180 / PI).mod(360.0)
}

fun Ligne.aContresens(lieu: Double, cap: Int?) = cap != null && ecartDeCap(cap.toDouble(), cap(lieu)) > ANGLE_CONTRESENS

fun ecartDeCap(a: Double, b: Double) = abs((a - b + 540).mod(360.0) - 180)

fun ecart(a: Point, b: Point) = hypot(
  (b.longitude() - a.longitude()) * cos((a.latitude() + b.latitude()) / 2 * PI / 180),
  b.latitude() - a.latitude(),
) * METRES_PAR_DEGRE

fun decaler(depuis: Point, cap: Double, metres: Double): Point = Point.fromLngLat(
  depuis.longitude() + metres * sin(cap * PI / 180) / (METRES_PAR_DEGRE * cos(depuis.latitude() * PI / 180)),
  depuis.latitude() + metres * cos(cap * PI / 180) / METRES_PAR_DEGRE,
)
