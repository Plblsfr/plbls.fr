package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.PointF
import android.graphics.RectF
import android.graphics.Typeface
import android.view.View.MeasureSpec
import androidx.core.graphics.createBitmap
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.Style
import org.maplibre.android.style.expressions.Expression.get
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory.circleColor
import org.maplibre.android.style.layers.PropertyFactory.circleRadius
import org.maplibre.android.style.layers.PropertyFactory.circleStrokeColor
import org.maplibre.android.style.layers.PropertyFactory.circleStrokeWidth
import org.maplibre.android.style.layers.PropertyFactory.iconAnchor
import org.maplibre.android.style.layers.PropertyFactory.iconImage
import org.maplibre.android.style.layers.PropertyFactory.iconOffset
import org.maplibre.android.style.layers.PropertyFactory.symbolSortKey
import org.maplibre.android.style.layers.SymbolLayer
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.Point

private const val ETIQUETTES = "etiquettes"
private const val POINTS = "etiquettes-points"
private const val RANG = "rang"
private const val IMAGE = "image"
private const val TAILLE_SP = 15f
private const val RAYON_DP = 5f
private const val BORD_DP = 2f
const val DOIGT_DP = 24f

data class Etiquette(val texte: String, val lieu: Point)

fun List<Lieu>.etiqueter() = map { Etiquette(it.valeur, Point.fromLngLat(it.longitude, it.latitude)) }

fun ecartee(trace: List<Point>, autres: List<List<Point>>): List<Point> {
  val communs = autres.flatten().toHashSet()
  return trace.filterNot(communs::contains)
}

fun etiqueter(trajets: List<Trajet>, choisi: Int): List<Etiquette?> = trajets.mapIndexed { i, trajet ->
  val propres = ecartee(trajet.trace, trajets.filterIndexed { j, _ -> j != i }.map(Trajet::trace))
  if (i == choisi || propres.isEmpty()) null else Etiquette(texteEcart(trajet, trajets[choisi]), propres[propres.size / 2])
}

fun trajetTouche(trajets: List<Trajet>, choisi: Int, latitude: Double, longitude: Double, toleranceM: Double): Int? =
  trajets.indices.sortedByDescending { it == choisi }.map { i ->
    val ligne = Ligne(trajets[i].trace)
    i to ligne.projeter(latitude, longitude, 0.0, ligne.longueur, ligne.longueur).first
  }.filter { it.second <= toleranceM }.minByOrNull { it.second }?.first

class Etiquettes(private val contexte: Context) {
  private var liste: List<Etiquette?> = emptyList()
  private val densite get() = contexte.resources.displayMetrics.density

  fun changer(liste: List<Etiquette?>, style: Style?): Boolean {
    if (liste == this.liste) return false
    this.liste = liste
    style?.let(::dessiner)
    return true
  }

  fun dessiner(style: Style) {
    val points = FeatureCollection.fromFeatures(
      liste.withIndex().mapNotNull { (rang, etiquette) ->
        if (etiquette == null) return@mapNotNull null
        val image = "$ETIQUETTES-${etiquette.texte}"
        if (etiquette.texte.isNotEmpty() && style.getImage(image) == null) style.addImage(image, dessiner(etiquette.texte))
        Feature.fromGeometry(etiquette.lieu).apply {
          addNumberProperty(RANG, rang)
          addStringProperty(IMAGE, image)
        }
      },
    )
    style.getSourceAs<GeoJsonSource>(ETIQUETTES)?.let {
      it.setGeoJson(points)
      return
    }
    style.addSource(GeoJsonSource(ETIQUETTES, points))
    style.addLayer(
      CircleLayer(POINTS, ETIQUETTES).withProperties(
        circleRadius(RAYON_DP), circleColor(contexte.getColor(R.color.encre)),
        circleStrokeWidth(BORD_DP), circleStrokeColor(contexte.getColor(R.color.encre_inverse)),
      ),
    )
    style.addLayer(
      SymbolLayer(ETIQUETTES, ETIQUETTES).withProperties(
        iconImage(get(IMAGE)), iconAnchor(Property.ICON_ANCHOR_BOTTOM), iconOffset(arrayOf(0f, -RAYON_DP - BORD_DP)), symbolSortKey(get(RANG)),
      ),
    )
  }

  fun touchee(carte: MapLibreMap, ici: PointF): Int? {
    val doigt = DOIGT_DP / 2 * densite
    val zone = RectF(ici.x - doigt, ici.y - doigt, ici.x + doigt, ici.y + doigt)
    return listOf(ETIQUETTES, POINTS).firstNotNullOfOrNull { couche ->
      carte.queryRenderedFeatures(zone, couche).minOfOrNull { it.getNumberProperty(RANG).toInt() }
    }
  }

  private fun dessiner(texte: String): Bitmap = contexte.pilule().run {
    text = texte
    textSize = TAILLE_SP
    typeface = Typeface.create(contexte.resources.getFont(R.font.instrument), 600, false)
    setTextColor(contexte.getColor(R.color.encre_inverse))
    backgroundTintList = contexte.getColorStateList(R.color.encre)
    measure(MeasureSpec.UNSPECIFIED, MeasureSpec.UNSPECIFIED)
    layout(0, 0, measuredWidth, measuredHeight)
    createBitmap(width, height).also {
      it.density = resources.displayMetrics.densityDpi
      draw(Canvas(it))
    }
  }
}
