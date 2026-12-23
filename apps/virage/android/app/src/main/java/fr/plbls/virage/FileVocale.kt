package fr.plbls.virage

private const val SECOURS_MS = 15_000L

enum class Parole(val attenteMs: Long) {
  CONSIGNE(4_000),
  ANNONCE(4_000),
  ALERTE(10_000),
}

data class Message(val texte: String, val parole: Parole, val depuis: Long)

class FileVocale {
  private val attente = ArrayDeque<Message>()
  private var enCours: Message? = null
  private var debut = 0L

  fun ajouter(texte: String, parole: Parole, maintenant: Long) {
    val message = Message(texte, parole, maintenant)
    if (parole != Parole.CONSIGNE) {
      attente += message
      return
    }
    attente.removeAll { it.parole != Parole.ALERTE }
    enCours?.takeIf { it.parole == Parole.ALERTE }?.let { attente.addFirst(it.copy(depuis = maintenant)) }
    enCours = null
    attente.addFirst(message)
  }

  fun occupee(maintenant: Long) = enCours != null && maintenant - debut < SECOURS_MS

  fun suivant(maintenant: Long): Message? {
    attente.removeAll { maintenant - it.depuis > it.parole.attenteMs }
    enCours = attente.removeFirstOrNull()
    debut = maintenant
    return enCours
  }

  fun finir() {
    enCours = null
  }

  fun vider() {
    attente.clear()
    enCours = null
  }
}
