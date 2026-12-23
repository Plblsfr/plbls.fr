package fr.plbls.virage

import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

private const val COTE = 120
private const val VERT = 0xFF2E9E6B.toInt()

class ModeleTest {
  private val octets = File("src/main/assets/voiture.glb").readBytes()
  private val voiture = lireModele(octets) { null }

  private fun IntArray.hauteurs(garder: (r: Int, v: Int, b: Int) -> Boolean) = indices
    .filter { this[it] ushr 24 == 0xFF && garder(this[it] shr 16 and 0xFF, this[it] shr 8 and 0xFF, this[it] and 0xFF) }
    .map { it / COTE }

  private fun rouge(r: Int, v: Int, b: Int) = r > 130 && r > 3 * v && r > 3 * b

  @Test
  fun lesFeuxArriereSontVersLeConducteur() {
    val image = rendre(voiture, COTE, 0f, 50f, VERT)
    val tout = image.hauteurs { _, _, _ -> true }
    val feux = image.hauteurs(::rouge)
    assertTrue(feux.size > 20)
    assertTrue(feux.min() > (tout.min() + tout.max()) / 2)
    assertTrue(rendre(voiture, COTE, 180f, 50f, VERT).hauteurs(::rouge).isEmpty())
  }

  @Test
  fun laPeintureChangeEtLeDessinTientDansLeCadre() {
    val image = rendre(voiture, COTE, 0f, 50f, VERT)
    assertTrue(image.hauteurs { r, v, _ -> v > r + 40 }.size > 500)
    for (cap in 0 until 360 step 30) {
      val dessin = rendre(voiture, COTE, cap.toFloat(), 40f, VERT)
      assertTrue((0 until COTE).all { dessin[it] == 0 && dessin[(COTE - 1) * COTE + it] == 0 && dessin[it * COTE] == 0 && dessin[it * COTE + COTE - 1] == 0 })
    }
    assertArrayEquals(rendre(voiture, COTE, 0f, 50f, VERT), rendre(voiture, COTE, 360f, 50f, VERT))
  }

  @Test
  fun litTexturesNoeudsEtIndices() {
    val modele = lireModele(carre()) { Texture(1, 1, intArrayOf(0xFF0000FF.toInt())) }
    assertEquals(2, modele.triangles)
    val milieu = rendre(modele, COTE, 0f, 0f, VERT)[COTE * COTE / 2 + COTE / 2]
    assertTrue(milieu and 0xFF > 150 && milieu shr 16 and 0xFF < 100)
  }

  @Test
  fun refuseLesFichiersAbimes() {
    val refuses = listOf(
      ByteArray(0),
      "solid piece".toByteArray(),
      octets.copyOf(octets.size / 2),
      carre(""","extensionsRequired":["KHR_draco_mesh_compression"]"""),
      carre(nombre = 900),
    )
    refuses.forEach { assertThrows(IOException::class.java) { lireModele(it) { null } } }
  }

  private fun carre(plus: String = "", nombre: Int = 6): ByteArray {
    val binaire = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN)
    listOf(-1f, 0f, -1f, 1f, 0f, -1f, 1f, 0f, 1f, -1f, 0f, 1f).forEach(binaire::putFloat)
    listOf(0, 1, 2, 0, 2, 3).forEach { binaire.putShort(it.toShort()) }
    binaire.putInt(0)
    val json = """{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],
      "nodes":[{"children":[1],"scale":[2,2,2]},{"mesh":0,"translation":[5,1,0]}],
      "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]}],
      "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}],
      "textures":[{"source":0}],"images":[{"bufferView":2,"mimeType":"image/png"}],
      "accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"},{"bufferView":1,"componentType":5123,"count":$nombre,"type":"SCALAR"}],
      "bufferViews":[{"buffer":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":12},{"buffer":0,"byteOffset":60,"byteLength":4}],
      "buffers":[{"byteLength":64}]$plus}""".toByteArray()
    val texte = json + ByteArray((4 - json.size % 4) % 4) { ' '.code.toByte() }
    return ByteBuffer.allocate(28 + texte.size + 64).order(ByteOrder.LITTLE_ENDIAN)
      .putInt(0x46546C67).putInt(2).putInt(28 + texte.size + 64)
      .putInt(texte.size).putInt(0x4E4F534A).put(texte)
      .putInt(64).putInt(0x004E4942).put(binaire.array()).array()
  }
}
