package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.net.Uri
import androidx.core.graphics.PathParser
import androidx.core.graphics.createBitmap
import java.io.File
import java.io.IOException
import kotlin.math.max
import kotlin.math.roundToInt

private const val COTE = 64f
private const val FLECHE_DP = 48
private const val BORD = 7f
private const val BLANC = 0xFFFFFDFB.toInt()
private const val IMAGE_PX = 256

enum class Forme(val titre: Int, val corps: String, val relief: String) {
  FLECHE(R.string.forme_fleche, "M32,7 L53,55 L32,45 L11,55 Z", "M32,7 L53,55 L32,45 Z"),
  GOUTTE(R.string.forme_goutte, "M32,5 L47,22 A20,20 0 1,1 17,22 Z", "M24,35 a8,8 0 1,0 16,0 a8,8 0 1,0 -16,0 Z"),
  VOITURE(
    R.string.forme_voiture,
    "M22,10 Q32,4 42,10 Q46,14 46,22 V51 Q46,59 38,59 H26 Q18,59 18,51 V22 Q18,14 22,10 Z",
    "M22,25 Q32,19 42,25 L39,33 H25 Z M25,46 H39 L42,52 Q32,56 22,52 Z",
  ),
  MOTO(
    R.string.forme_moto,
    "M32,4 Q37,4 37,13 V17 H48 Q51,17 51,20 Q51,23 48,23 H39 Q43,31 40,41 L38,56 Q37,60 32,60 Q27,60 26,56 L24,41 Q21,31 25,23 H16 Q13,23 13,20 Q13,17 16,17 H27 V13 Q27,4 32,4 Z",
    "M32,29 Q37,29 36,38 L35,48 Q32,51 29,48 L28,38 Q27,29 32,29 Z",
  ),
  FUSEE(
    R.string.forme_fusee,
    "M32,4 Q45,15 45,34 L55,47 V57 L42,51 H22 L9,57 V47 L19,34 Q19,15 32,4 Z",
    "M26,27 a6,6 0 1,0 12,0 a6,6 0 1,0 -12,0 Z",
  ),
  LOUP(
    R.string.forme_loup,
    "M12,3.5 L26,12.5 L38,12.5 L52,3.5 L53.5,23 L59.5,34 L52.5,35.5 L54.5,44.5 L44,49.5 L32,60 L20,49.5 L9.5,44.5 L11.5,35.5 L4.5,34 L10.5,23 Z",
    "M16,31 a3.5,3.5 0 1,0 7,0 a3.5,3.5 0 1,0 -7,0 Z M41,31 a3.5,3.5 0 1,0 7,0 a3.5,3.5 0 1,0 -7,0 Z M27,47 H37 L32,53 Z",
  ),
  IMAGE(R.string.forme_image, "", ""),
}

enum class Teinte(val titre: Int, val couleur: Int, val relief: Int) {
  ROSE(R.string.teinte_rose, 0xFFD0688A.toInt(), 0xFFA3304F.toInt()),
  VIOLET(R.string.teinte_violet, 0xFF6A5FA8.toInt(), 0xFF3A3550.toInt()),
  BLEU(R.string.teinte_bleu, 0xFF2F7DD1.toInt(), 0xFF1B4F8C.toInt()),
  VERT(R.string.teinte_vert, 0xFF2E9E6B.toInt(), 0xFF1A6344.toInt()),
  AMBRE(R.string.teinte_ambre, 0xFFF0A93A.toInt(), 0xFFA8660B.toInt()),
  NOIR(R.string.teinte_noir, 0xFF2B2724.toInt(), 0xFF8C837B.toInt()),
}

data class Fleche(val forme: Forme, val teinte: Teinte, val image: Long = 0)

fun Context.dessiner(fleche: Fleche): Bitmap {
  val cote = (FLECHE_DP * resources.displayMetrics.density).roundToInt()
  val dessin = createBitmap(cote, cote)
  val toile = Canvas(dessin)
  val image = if (fleche.forme == Forme.IMAGE) BitmapFactory.decodeFile(virage.reglages.image.path) else null
  if (image != null) {
    val echelle = cote.toFloat() / max(image.width, image.height)
    val (x, y) = (cote - image.width * echelle) / 2 to (cote - image.height * echelle) / 2
    toile.drawBitmap(image, null, RectF(x, y, cote - x, cote - y), Paint(Paint.FILTER_BITMAP_FLAG))
    return dessin
  }
  val forme = fleche.forme.takeUnless { it == Forme.IMAGE } ?: Forme.FLECHE
  toile.scale(cote / COTE, cote / COTE)
  val corps = PathParser.createPathFromPathData(forme.corps)
  val pinceau = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = BLANC
    style = Paint.Style.STROKE
    strokeWidth = BORD
    strokeJoin = Paint.Join.ROUND
  }
  toile.drawPath(corps, pinceau)
  pinceau.style = Paint.Style.FILL
  pinceau.color = fleche.teinte.couleur
  toile.drawPath(corps, pinceau)
  pinceau.color = fleche.teinte.relief
  toile.drawPath(PathParser.createPathFromPathData(forme.relief), pinceau)
  return dessin
}

@Throws(IOException::class)
fun lireImage(contexte: Context, adresse: Uri, vers: File) {
  val image = ImageDecoder.decodeBitmap(ImageDecoder.createSource(contexte.contentResolver, adresse)) { decodeur, infos, _ ->
    val echelle = IMAGE_PX.toFloat() / max(infos.size.width, infos.size.height)
    decodeur.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    decodeur.setTargetSize((infos.size.width * echelle).roundToInt().coerceAtLeast(1), (infos.size.height * echelle).roundToInt().coerceAtLeast(1))
  }
  val sortie = if (image.hasAlpha()) image else arrondir(image)
  vers.outputStream().use { sortie.compress(Bitmap.CompressFormat.PNG, 100, it) }
}

private fun arrondir(image: Bitmap): Bitmap {
  val cote = minOf(image.width, image.height)
  val rond = createBitmap(cote, cote)
  Canvas(rond).apply {
    clipPath(Path().apply { addCircle(cote / 2f, cote / 2f, cote / 2f, Path.Direction.CW) })
    drawBitmap(image, (cote - image.width) / 2f, (cote - image.height) / 2f, null)
  }
  return rond
}
