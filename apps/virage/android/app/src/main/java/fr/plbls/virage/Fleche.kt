package fr.plbls.virage

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BlurMaskFilter
import android.graphics.Canvas
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.net.Uri
import androidx.core.graphics.ColorUtils
import androidx.core.graphics.PathParser
import androidx.core.graphics.createBitmap
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin

private const val COTE = 64f
private const val EPAISSEUR = 9f
private const val PART_FORME = 0.5f
private const val OMBRE = 0x59000000
private const val DIRECTIONS = 24
private const val INCLINAISON_MIN = 40f
private const val BLANC = 0xFFFFFDFB.toInt()
private const val IMAGE_PX = 256
private const val TEXTURE_PX = 1024
const val APERCU_CAP = -35f
const val APERCU_INCLINAISON = 58f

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
  MODELE(R.string.forme_modele, "", ""),
  IMAGE(R.string.forme_image, "", ""),
  ;

  val importee get() = this == MODELE || this == IMAGE
}

enum class Teinte(val titre: Int, val couleur: Int, val relief: Int) {
  ROSE(R.string.teinte_rose, 0xFFD0688A.toInt(), 0xFFA3304F.toInt()),
  VIOLET(R.string.teinte_violet, 0xFF6A5FA8.toInt(), 0xFF3A3550.toInt()),
  BLEU(R.string.teinte_bleu, 0xFF2F7DD1.toInt(), 0xFF1B4F8C.toInt()),
  VERT(R.string.teinte_vert, 0xFF2E9E6B.toInt(), 0xFF1A6344.toInt()),
  AMBRE(R.string.teinte_ambre, 0xFFF0A93A.toInt(), 0xFFA8660B.toInt()),
  NOIR(R.string.teinte_noir, 0xFF2B2724.toInt(), 0xFF8C837B.toInt()),
}

enum class Taille(val titre: Int, val dp: Int) {
  PETITE(R.string.taille_petite, 84),
  MOYENNE(R.string.taille_moyenne, 120),
  GRANDE(R.string.taille_grande, 160),
}

enum class Contour(val titre: Int, val dp: Float) {
  AUCUN(R.string.contour_aucun, 0f),
  FIN(R.string.contour_fin, 1.5f),
  EPAIS(R.string.contour_epais, 3.5f),
}

data class Fleche(
  val forme: Forme,
  val teinte: Teinte,
  val taille: Taille = Taille.MOYENNE,
  val contour: Contour = Contour.FIN,
  val quarts: Int = 0,
  val fichier: Long = 0,
)

fun Context.dessiner(fleche: Fleche, cap: Float, inclinaison: Float): Bitmap {
  val densite = resources.displayMetrics.density
  val cote = (fleche.taille.dp * densite).roundToInt()
  val vue = inclinaison.coerceAtLeast(INCLINAISON_MIN)
  val image = if (fleche.forme == Forme.IMAGE) BitmapFactory.decodeFile(virage.reglages.image.path) else null
  val modele = when (fleche.forme) {
    Forme.VOITURE -> virage.modeles.voiture
    Forme.MODELE -> virage.modeles.importe(fleche.fichier)
    else -> null
  }
  val corps = createBitmap(cote, cote)
  val ombre = createBitmap(cote, cote)
  val forme = fleche.forme.takeUnless(Forme::importee) ?: Forme.FLECHE
  if (image != null) {
    poser(image, corps)
  } else if (modele != null) {
    val marge = (cote * 0.08f).roundToInt()
    val utile = cote - 2 * marge
    val oriente = cap + 90 * fleche.quarts
    corps.setPixels(rendre(modele, utile, oriente, vue, fleche.teinte.couleur), 0, utile, marge, marge, utile, utile)
    ombre.setPixels(rendre(modele, utile, oriente, vue, 0, aPlat = true), 0, utile, marge, marge, utile, utile)
  } else {
    extruder(forme, fleche.teinte, corps, ombre, cap, vue)
  }
  val dessin = createBitmap(cote, cote)
  val toile = Canvas(dessin)
  val decalage = IntArray(2)
  val floue = ombre.extractAlpha(Paint().apply { maskFilter = BlurMaskFilter(cote * 0.06f, BlurMaskFilter.Blur.NORMAL) }, decalage)
  toile.drawBitmap(floue, decalage[0] + cote * 0.02f, decalage[1] + cote * 0.03f, Paint().apply { color = OMBRE })
  if (fleche.contour != Contour.AUCUN) {
    val bord = corps.extractAlpha()
    val blanc = Paint(Paint.FILTER_BITMAP_FLAG).apply { color = BLANC }
    repeat(DIRECTIONS) {
      val angle = 2 * PI * it / DIRECTIONS
      toile.drawBitmap(bord, (cos(angle) * fleche.contour.dp * densite).toFloat(), (sin(angle) * fleche.contour.dp * densite).toFloat(), blanc)
    }
  }
  toile.drawBitmap(corps, 0f, 0f, null)
  return dessin
}

private fun poser(image: Bitmap, sur: Bitmap) {
  val cote = sur.width * PART_FORME
  val echelle = cote / max(image.width, image.height)
  val (x, y) = (sur.width - image.width * echelle) / 2 to (sur.height - image.height * echelle) / 2
  Canvas(sur).drawBitmap(image, null, RectF(x, y, sur.width - x, sur.height - y), Paint(Paint.FILTER_BITMAP_FLAG))
}

private fun extruder(forme: Forme, teinte: Teinte, corps: Bitmap, ombre: Bitmap, cap: Float, inclinaison: Float) {
  val contour = PathParser.createPathFromPathData(forme.corps)
  val echelle = corps.width * PART_FORME / COTE
  val vue = Math.toRadians(inclinaison.toDouble())
  val hauteur = EPAISSEUR * echelle * sin(vue).toFloat()
  val pinceau = Paint(Paint.ANTI_ALIAS_FLAG)
  fun etage(sur: Bitmap, leve: Float, trace: Path, couleur: Int) {
    pinceau.color = couleur
    Canvas(sur).apply {
      translate(sur.width / 2f, sur.height / 2f - leve)
      scale(1f, cos(vue).toFloat())
      rotate(cap)
      scale(echelle, echelle)
      translate(-COTE / 2, -COTE / 2)
      drawPath(trace, pinceau)
    }
  }
  etage(ombre, 0f, contour, BLANC)
  val flanc = ColorUtils.blendARGB(teinte.relief, 0xFF000000.toInt(), 0.3f)
  for (leve in 0..hauteur.toInt()) etage(corps, leve.toFloat(), contour, flanc)
  etage(corps, hauteur, contour, teinte.couleur)
  etage(corps, hauteur, PathParser.createPathFromPathData(forme.relief), teinte.relief)
}

class Modeles(private val contexte: Context, private val fichier: File) {
  private var garde: Pair<Long, Modele?>? = null
  val voiture by lazy { lireModele(contexte.assets.open("voiture.glb").use { it.readBytes() }, ::lireTexture) }

  @Synchronized
  fun importe(version: Long): Modele? {
    garde?.takeIf { it.first == version }?.let { return it.second }
    val modele = try {
      lireModele(fichier.readBytes(), ::lireTexture)
    } catch (_: IOException) {
      null
    }
    garde = version to modele
    return modele
  }
}

fun lireTexture(octets: ByteArray): Texture? {
  val infos = BitmapFactory.Options().apply { inJustDecodeBounds = true }
  BitmapFactory.decodeByteArray(octets, 0, octets.size, infos)
  val reglages = BitmapFactory.Options().apply {
    inPremultiplied = false
    inSampleSize = (max(infos.outWidth, infos.outHeight) / TEXTURE_PX).coerceAtLeast(1)
  }
  val image = BitmapFactory.decodeByteArray(octets, 0, octets.size, reglages) ?: return null
  val points = IntArray(image.width * image.height)
  image.getPixels(points, 0, image.width, 0, 0, image.width, image.height)
  return Texture(image.width, image.height, points)
}

@Throws(IOException::class)
fun copierModele(contexte: Context, adresse: Uri, vers: File) {
  val octets = contexte.contentResolver.openInputStream(adresse)?.use { entree ->
    ByteArrayOutputStream().also { sortie ->
      val bloc = ByteArray(1 shl 16)
      while (true) {
        val lus = entree.read(bloc)
        if (lus < 0) break
        sortie.write(bloc, 0, lus)
        if (sortie.size() > MODELE_OCTETS_MAX) throw IOException("modèle trop lourd")
      }
    }.toByteArray()
  } ?: throw IOException("modèle introuvable")
  lireModele(octets, ::lireTexture)
  vers.writeBytes(octets)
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
