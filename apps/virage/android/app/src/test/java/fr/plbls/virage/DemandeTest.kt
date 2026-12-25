package fr.plbls.virage

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DemandeTest {
  private fun point(nom: String) = Demande.Point(Lieu(nom, "", 45.9019, 6.1219))

  @Test
  fun litUnPoint() {
    assertEquals(point(""), lireDemande("geo:45.9019,6.1219"))
    assertEquals(point(""), lireDemande("GEO:45.9019,6.1219,430;u=35?z=11"))
    assertEquals(point("Gare d'Annecy"), lireDemande("geo:45.9019,6.1219?q=Gare%20d%27Annecy"))
    assertEquals(point("Gare d'Annecy"), lireDemande("geo:0,0?q=45.9019%2C6.1219(Gare+d%27Annecy)&z=12"))
    assertEquals(point("Gare d'Annecy"), lireDemande("geo:45.9,6.1?intent=navigation&q=45.9019,6.1219(Gare+d'Annecy)"))
  }

  @Test
  fun litUnTexte() {
    assertEquals(Demande.Texte("12 rue de la Gare, Annecy"), lireDemande("geo:0,0?q=12+rue+de+la+Gare,+Annecy&intent=navigation"))
    assertEquals(Demande.Texte("café à Lyon"), lireDemande("geo:0,0?mode=d&q=caf%C3%A9%20%C3%A0+Lyon"))
  }

  @Test
  fun refuseLeReste() {
    listOf("geo:", "geo:0,0", "geo:0,0?q=", "geo:0,0?q=%zz", "geo:91,6", "geo:45.9,181", "fr.plbls.virage:/callback?code=abc&state=def", "https://plbls.fr/?q=45.9,6.1")
      .forEach { assertNull(it, lireDemande(it)) }
  }
}
