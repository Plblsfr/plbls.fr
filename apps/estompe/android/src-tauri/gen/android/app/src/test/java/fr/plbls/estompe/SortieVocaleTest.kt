package fr.plbls.estompe

import android.media.AudioDeviceInfo
import fr.plbls.estompe.SortieVocale.CASQUE
import fr.plbls.estompe.SortieVocale.ECOUTEUR
import fr.plbls.estompe.SortieVocale.HAUT_PARLEUR
import org.junit.Assert.assertEquals
import org.junit.Test

class SortieVocaleTest {
  private val telephone = SortieVocale.disponibles(listOf(AudioDeviceInfo.TYPE_BUILTIN_EARPIECE, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER))

  @Test fun `sans casque, le choix est suivi`() {
    assertEquals(listOf(HAUT_PARLEUR, ECOUTEUR), telephone)
    assertEquals(HAUT_PARLEUR, SortieVocale.retenue(telephone, HAUT_PARLEUR, false))
    assertEquals(ECOUTEUR, SortieVocale.retenue(telephone, ECOUTEUR, false))
  }

  @Test fun `un casque branché passe devant, sauf si on le quitte exprès`() {
    val casque = SortieVocale.disponibles(listOf(AudioDeviceInfo.TYPE_BUILTIN_EARPIECE, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER, AudioDeviceInfo.TYPE_BLUETOOTH_SCO))
    assertEquals(CASQUE, SortieVocale.retenue(casque, ECOUTEUR, false))
    assertEquals(ECOUTEUR, SortieVocale.retenue(casque, ECOUTEUR, true))
  }

  @Test fun `une tablette sans écouteur garde le haut-parleur`() {
    assertEquals(HAUT_PARLEUR, SortieVocale.retenue(listOf(HAUT_PARLEUR), ECOUTEUR, false))
  }
}
