package fr.plbls.virage

import java.io.IOException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

const val MODELE_OCTETS_MAX = 20 * 1024 * 1024
const val TRIANGLES_MAX = 150_000
private const val GLB = 0x46546C67
private const val BLOC_JSON = 0x4E4F534A
private const val BLOC_BINAIRE = 0x004E4942
private const val PEINTURE = "carrosserie"
private const val PAR_SOMMET = 11
private const val LISSAGE = 2
private val IDENTITE = FloatArray(16) { if (it % 5 == 0) 1f else 0f }

class Texture(val largeur: Int, val hauteur: Int, val points: IntArray)

class Matiere(val couleur: FloatArray, val texture: Texture?, val decoupe: Float, val peinte: Boolean)

class Modele(val sommets: FloatArray, val matieres: List<Matiere>, val parTriangle: IntArray) {
  val triangles get() = parTriangle.size
}

@Throws(IOException::class)
fun lireModele(octets: ByteArray, decoder: (ByteArray) -> Texture?): Modele = try {
  Lecture(octets, decoder).lire()
} catch (erreur: JSONException) {
  throw IOException("modèle illisible", erreur)
} catch (erreur: RuntimeException) {
  throw IOException("modèle illisible", erreur)
}

private class Lecture(octets: ByteArray, private val decoder: (ByteArray) -> Texture?) {
  private val fichier = ByteBuffer.wrap(octets).order(ByteOrder.LITTLE_ENDIAN)
  private val binaire: Int
  private val gltf: JSONObject
  private val textures = mutableMapOf<Int, Texture?>()
  private val sommets = mutableListOf<FloatArray>()
  private val parTriangle = mutableListOf<IntArray>()
  private var total = 0

  init {
    if (fichier.getInt(0) != GLB || fichier.getInt(4) != 2) throw IOException("pas un fichier GLB 2")
    val taille = fichier.getInt(12)
    if (fichier.getInt(16) != BLOC_JSON) throw IOException("bloc JSON absent")
    gltf = JSONObject(String(octets, 20, taille, Charsets.UTF_8))
    val suite = 20 + taille
    binaire = if (suite + 8 <= octets.size && fichier.getInt(suite + 4) == BLOC_BINAIRE) suite + 8 else octets.size
  }

  fun lire(): Modele {
    val exigees = gltf.optJSONArray("extensionsRequired")?.toString().orEmpty()
    if ("draco" in exigees || "meshopt" in exigees) throw IOException("modèle compressé")
    val matieres = gltf.optJSONArray("materials").objets().map(::lireMatiere) + Matiere(floatArrayOf(1f, 1f, 1f), null, 0f, false)
    val vus = mutableSetOf<Int>()
    fun parcourir(indice: Int, parent: FloatArray) {
      if (!vus.add(indice)) return
      val noeud = gltf.getJSONArray("nodes").getJSONObject(indice)
      val place = multiplier(parent, transformation(noeud))
      if (noeud.has("mesh")) {
        gltf.getJSONArray("meshes").getJSONObject(noeud.getInt("mesh")).getJSONArray("primitives").objets()
          .forEach { lirePrimitive(it, place, matieres.lastIndex) }
      }
      noeud.optJSONArray("children").entiers().forEach { parcourir(it, place) }
    }
    gltf.getJSONArray("scenes").getJSONObject(gltf.optInt("scene")).optJSONArray("nodes").entiers().forEach { parcourir(it, IDENTITE) }
    if (total == 0) throw IOException("aucun triangle")
    return Modele(normaliser(reunir()), matieres, parTriangle.flatMap(IntArray::asIterable).toIntArray())
  }

  private fun reunir(): FloatArray {
    val tout = FloatArray(sommets.sumOf(FloatArray::size))
    var place = 0
    sommets.forEach {
      it.copyInto(tout, place)
      place += it.size
    }
    return tout
  }

  private fun lireMatiere(matiere: JSONObject): Matiere {
    val base = matiere.optJSONObject("pbrMetallicRoughness")
    val facteur = base?.optJSONArray("baseColorFactor")
    val texture = base?.optJSONObject("baseColorTexture")?.optInt("index", -1) ?: -1
    return Matiere(
      FloatArray(3) { facteur?.getDouble(it)?.toFloat() ?: 1f },
      if (texture < 0) null else textures.getOrPut(texture) { lireTexture(texture) },
      if (matiere.optString("alphaMode") == "MASK") matiere.optDouble("alphaCutoff", 0.5).toFloat() else 0f,
      matiere.optString("name") == PEINTURE,
    )
  }

  private fun lireTexture(indice: Int): Texture? {
    val source = gltf.getJSONArray("textures").getJSONObject(indice).optInt("source", -1)
    if (source < 0) return null
    val vue = gltf.getJSONArray("images").getJSONObject(source).optInt("bufferView", -1)
    if (vue < 0) return null
    val zone = gltf.getJSONArray("bufferViews").getJSONObject(vue)
    val debut = binaire + zone.optInt("byteOffset")
    return decoder(fichier.array().copyOfRange(debut, debut + zone.getInt("byteLength")))
  }

  private fun lirePrimitive(primitive: JSONObject, place: FloatArray, parDefaut: Int) {
    if (primitive.optInt("mode", 4) != 4) return
    val attributs = primitive.getJSONObject("attributes")
    val positions = lireSuite(attributs.optInt("POSITION", -1), 3) ?: return
    val normales = lireSuite(attributs.optInt("NORMAL", -1), 3)
    val reperes = lireSuite(attributs.optInt("TEXCOORD_0", -1), 2)
    val couleurs = lireSuite(attributs.optInt("COLOR_0", -1), 3)
    val indices = lireSuite(primitive.optInt("indices", -1), 1)
    val nombre = (indices?.size ?: (positions.size / 3)) / 3
    total += nombre
    if (total > TRIANGLES_MAX) throw IOException("trop de triangles")
    val cofacteurs = cofacteurs(place)
    val sortie = FloatArray(nombre * 3 * PAR_SOMMET)
    for (coin in 0 until nombre * 3) {
      val i = indices?.get(coin)?.toInt() ?: coin
      val s = coin * PAR_SOMMET
      val (x, y, z) = Triple(positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2])
      for (axe in 0..2) sortie[s + axe] = place[axe] * x + place[4 + axe] * y + place[8 + axe] * z + place[12 + axe]
      if (normales != null) {
        for (axe in 0..2) {
          sortie[s + 3 + axe] = cofacteurs[axe] * normales[i * 3] + cofacteurs[3 + axe] * normales[i * 3 + 1] + cofacteurs[6 + axe] * normales[i * 3 + 2]
        }
        unite(sortie, s + 3)
      }
      if (reperes != null) for (axe in 0..1) sortie[s + 6 + axe] = reperes[i * 2 + axe]
      for (canal in 0..2) sortie[s + 8 + canal] = couleurs?.get(i * 3 + canal) ?: 1f
    }
    if (normales == null) for (triangle in 0 until nombre) poserNormale(sortie, triangle * 3 * PAR_SOMMET)
    sommets += sortie
    val matiere = primitive.optInt("material", parDefaut)
    parTriangle += IntArray(nombre) { matiere }
  }

  private fun lireSuite(indice: Int, composantes: Int): FloatArray? {
    if (indice < 0) return null
    val acces = gltf.getJSONArray("accessors").getJSONObject(indice)
    if (acces.has("sparse") || !acces.has("bufferView")) throw IOException("données éparses")
    val vue = gltf.getJSONArray("bufferViews").getJSONObject(acces.getInt("bufferView"))
    if (vue.optInt("buffer") != 0) throw IOException("données hors du fichier")
    val type = acces.getInt("componentType")
    val octets = when (type) {
      5120, 5121 -> 1
      5122, 5123 -> 2
      5125, 5126 -> 4
      else -> throw IOException("type inconnu")
    }
    val presentes = mapOf("SCALAR" to 1, "VEC2" to 2, "VEC3" to 3, "VEC4" to 4)[acces.getString("type")] ?: 0
    if (presentes < composantes) throw IOException("composantes manquantes")
    val pas = vue.optInt("byteStride").takeIf { it > 0 } ?: (presentes * octets)
    val debut = binaire + vue.optInt("byteOffset") + acces.optInt("byteOffset")
    val nombre = acces.getInt("count")
    if (nombre < 0 || debut + (nombre - 1L) * pas + composantes * octets > fichier.capacity()) throw IOException("fichier tronqué")
    val diviseur = if (!acces.optBoolean("normalized")) 1f else mapOf(5120 to 127f, 5121 to 255f, 5122 to 32767f, 5123 to 65535f)[type] ?: 1f
    return FloatArray(nombre * composantes) {
      val ou = debut + it / composantes * pas + it % composantes * octets
      when (type) {
        5120 -> fichier.get(ou).toFloat()
        5121 -> (fichier.get(ou).toInt() and 0xFF).toFloat()
        5122 -> fichier.getShort(ou).toFloat()
        5123 -> (fichier.getShort(ou).toInt() and 0xFFFF).toFloat()
        5125 -> fichier.getInt(ou).toFloat()
        else -> fichier.getFloat(ou)
      } / diviseur
    }
  }
}

private fun JSONArray?.entiers() = this?.let { liste -> (0 until liste.length()).map(liste::getInt) }.orEmpty()

private fun transformation(noeud: JSONObject): FloatArray {
  noeud.optJSONArray("matrix")?.let { m -> return FloatArray(16) { m.getDouble(it).toFloat() } }
  fun valeurs(nom: String, defaut: FloatArray) =
    noeud.optJSONArray(nom)?.let { v -> FloatArray(defaut.size) { v.getDouble(it).toFloat() } } ?: defaut
  val (tx, ty, tz) = valeurs("translation", FloatArray(3))
  val (x, y, z, w) = valeurs("rotation", floatArrayOf(0f, 0f, 0f, 1f))
  val (ex, ey, ez) = valeurs("scale", floatArrayOf(1f, 1f, 1f))
  return floatArrayOf(
    (1 - 2 * (y * y + z * z)) * ex, 2 * (x * y + z * w) * ex, 2 * (x * z - y * w) * ex, 0f,
    2 * (x * y - z * w) * ey, (1 - 2 * (x * x + z * z)) * ey, 2 * (y * z + x * w) * ey, 0f,
    2 * (x * z + y * w) * ez, 2 * (y * z - x * w) * ez, (1 - 2 * (x * x + y * y)) * ez, 0f,
    tx, ty, tz, 1f,
  )
}

private fun multiplier(a: FloatArray, b: FloatArray) = FloatArray(16) { i ->
  (0..3).sumOf { (a[it * 4 + i % 4] * b[i / 4 * 4 + it]).toDouble() }.toFloat()
}

private fun cofacteurs(m: FloatArray) = floatArrayOf(
  m[5] * m[10] - m[6] * m[9], m[6] * m[8] - m[4] * m[10], m[4] * m[9] - m[5] * m[8],
  m[9] * m[2] - m[10] * m[1], m[10] * m[0] - m[8] * m[2], m[8] * m[1] - m[9] * m[0],
  m[1] * m[6] - m[2] * m[5], m[2] * m[4] - m[0] * m[6], m[0] * m[5] - m[1] * m[4],
)

private fun unite(v: FloatArray, i: Int) {
  val norme = sqrt(v[i] * v[i] + v[i + 1] * v[i + 1] + v[i + 2] * v[i + 2])
  if (norme > 0) for (axe in 0..2) v[i + axe] /= norme
}

private fun poserNormale(v: FloatArray, a: Int) {
  val (b, c) = a + PAR_SOMMET to a + 2 * PAR_SOMMET
  val (ux, uy, uz) = Triple(v[b] - v[a], v[b + 1] - v[a + 1], v[b + 2] - v[a + 2])
  val (wx, wy, wz) = Triple(v[c] - v[a], v[c + 1] - v[a + 1], v[c + 2] - v[a + 2])
  for (coin in listOf(a, b, c)) {
    v[coin + 3] = uy * wz - uz * wy
    v[coin + 4] = uz * wx - ux * wz
    v[coin + 5] = ux * wy - uy * wx
    unite(v, coin + 3)
  }
}

private fun normaliser(sommets: FloatArray): FloatArray {
  val bas = FloatArray(3) { Float.MAX_VALUE }
  val haut = FloatArray(3) { -Float.MAX_VALUE }
  for (s in sommets.indices step PAR_SOMMET) {
    for (axe in 0..2) {
      val valeur = sommets[s + axe]
      if (!valeur.isFinite()) throw IOException("position invalide")
      bas[axe] = min(bas[axe], valeur)
      haut[axe] = max(haut[axe], valeur)
    }
  }
  val milieu = floatArrayOf((bas[0] + haut[0]) / 2, bas[1], (bas[2] + haut[2]) / 2)
  var portee = 0f
  for (s in sommets.indices step PAR_SOMMET) {
    for (axe in 0..2) sommets[s + axe] -= milieu[axe]
    portee = max(portee, sqrt(sommets[s].pow(2) + sommets[s + 1].pow(2) + sommets[s + 2].pow(2)))
  }
  if (portee <= 0f) throw IOException("modèle vide")
  for (s in sommets.indices step PAR_SOMMET) for (axe in 0..2) sommets[s + axe] /= portee
  return sommets
}

fun rendre(modele: Modele, cote: Int, cap: Float, inclinaison: Float, peinture: Int, aPlat: Boolean = false): IntArray {
  val grand = cote * LISSAGE
  val image = IntArray(grand * grand)
  val profondeur = FloatArray(grand * grand) { -Float.MAX_VALUE }
  val (sinCap, cosCap) = sin(Math.toRadians(cap.toDouble())).toFloat() to cos(Math.toRadians(cap.toDouble())).toFloat()
  val (sinVue, cosVue) = sin(Math.toRadians(inclinaison.toDouble())).toFloat() to cos(Math.toRadians(inclinaison.toDouble())).toFloat()
  val teinte = FloatArray(3) { lineaire(peinture shr (16 - 8 * it) and 0xFF) }
  val v = modele.sommets
  val x = FloatArray(3)
  val y = FloatArray(3)
  val z = FloatArray(3)
  val lumiere = Array(3) { FloatArray(2) }
  for (triangle in 0 until modele.triangles) {
    val matiere = modele.matieres[modele.parTriangle[triangle]]
    val base = if (matiere.peinte) teinte else matiere.couleur
    val debut = triangle * 3 * PAR_SOMMET
    for (coin in 0..2) {
      val s = debut + coin * PAR_SOMMET
      val hauteur = if (aPlat) 0f else v[s + 1]
      val devant = v[s] * sinCap + v[s + 2] * cosCap
      x[coin] = grand / 2f * (1 + v[s + 2] * sinCap - v[s] * cosCap)
      y[coin] = grand / 2f * (1 - devant * cosVue - hauteur * sinVue)
      z[coin] = hauteur * cosVue - devant * sinVue
      if (!aPlat) eclairer(v, s, sinCap, cosCap, sinVue, cosVue, lumiere[coin])
    }
    val aire = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
    if (aire == 0f) continue
    val lignes = max(0, floor(y.min()).toInt())..min(grand - 1, ceil(y.max()).toInt())
    val colonnes = max(0, floor(x.min()).toInt())..min(grand - 1, ceil(x.max()).toInt())
    for (ligne in lignes) for (colonne in colonnes) {
      val (px, py) = colonne + 0.5f to ligne + 0.5f
      val b = ((px - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (py - y[0])) / aire
      val c = ((x[1] - x[0]) * (py - y[0]) - (px - x[0]) * (y[1] - y[0])) / aire
      val a = 1 - b - c
      if (a < 0 || b < 0 || c < 0) continue
      val ou = ligne * grand + colonne
      val loin = a * z[0] + b * z[1] + c * z[2]
      if (loin <= profondeur[ou]) continue
      if (aPlat) {
        image[ou] = 0xFF shl 24
        continue
      }
      fun moyenne(champ: Int) =
        a * v[debut + champ] + b * v[debut + PAR_SOMMET + champ] + c * v[debut + 2 * PAR_SOMMET + champ]
      val texel = matiere.texture?.let { it.points[case(moyenne(7), it.hauteur) * it.largeur + case(moyenne(6), it.largeur)] } ?: -1
      if ((texel ushr 24) / 255f < matiere.decoupe) continue
      profondeur[ou] = loin
      val diffuse = a * lumiere[0][0] + b * lumiere[1][0] + c * lumiere[2][0]
      val eclat = a * lumiere[0][1] + b * lumiere[1][1] + c * lumiere[2][1]
      var couleur = 0xFF
      for (canal in 0..2) {
        val clarte = base[canal] * moyenne(8 + canal) * lineaire(texel shr (16 - 8 * canal) and 0xFF) * diffuse + eclat
        couleur = couleur shl 8 or encoder(clarte)
      }
      image[ou] = couleur
    }
  }
  return reduire(image, cote)
}

private fun eclairer(v: FloatArray, s: Int, sinCap: Float, cosCap: Float, sinVue: Float, cosVue: Float, vers: FloatArray) {
  val devant = v[s + 3] * sinCap + v[s + 5] * cosCap
  var droite = v[s + 5] * sinCap - v[s + 3] * cosCap
  var haut = devant * cosVue + v[s + 4] * sinVue
  var face = v[s + 4] * cosVue - devant * sinVue
  if (face < 0) {
    droite = -droite
    haut = -haut
    face = -face
  }
  vers[0] = 0.42f + 0.85f * max(0f, -0.42f * droite + 0.62f * haut + 0.66f * face)
  vers[1] = 0.22f * max(0f, -0.23f * droite + 0.34f * haut + 0.91f * face).pow(24)
}

private fun case(repere: Float, taille: Int) = ((repere - floor(repere)) * taille).toInt().coerceIn(0, taille - 1)

private val LINEAIRES = FloatArray(256) { (it / 255f).pow(2.2f) }

private fun lineaire(valeur: Int) = LINEAIRES[valeur]

private fun encoder(clarte: Float) = (255 * clarte.coerceIn(0f, 1f).pow(1 / 2.2f)).roundToInt()

private fun reduire(image: IntArray, cote: Int) = IntArray(cote * cote) { ou ->
  var (alpha, rouge, vert, bleu) = listOf(0, 0, 0, 0)
  for (i in 0 until LISSAGE) for (j in 0 until LISSAGE) {
    val point = image[(ou / cote * LISSAGE + i) * cote * LISSAGE + ou % cote * LISSAGE + j]
    if (point == 0) continue
    alpha++
    rouge += point shr 16 and 0xFF
    vert += point shr 8 and 0xFF
    bleu += point and 0xFF
  }
  if (alpha == 0) 0 else (255 * alpha / (LISSAGE * LISSAGE) shl 24) or (rouge / alpha shl 16) or (vert / alpha shl 8) or bleu / alpha
}
