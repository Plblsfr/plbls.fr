package fr.plbls.virage

private const val SECOURS_MS = 15_000L

enum class Parole(val attenteMs: Long) {
  CONSIGNE(Long.MAX_VALUE),
  ANNONCE(Long.MAX_VALUE),
  ALERTE(10_000),
}

data class Message(val parole: Parole, val depuis: Long, val numero: Int, val texte: () -> String?)

class FileVocale(private val noter: (String, Message) -> Unit = { _, _ -> }) {
  private val attente = ArrayDeque<Message>()
  private var enCours: Message? = null
  private var debut = 0L
  private var numero = 0

  fun ajouter(parole: Parole, maintenant: Long, texte: () -> String?) {
    val message = Message(parole, maintenant, ++numero, texte)
    noter("ajoutee", message)
    if (parole != Parole.CONSIGNE) {
      if (parole == Parole.ANNONCE) attente.removeAll { it.parole == Parole.ANNONCE }
      attente += message
      return
    }
    attente.removeAll { it.parole != Parole.ALERTE }
    enCours?.takeIf { it.parole == Parole.ALERTE }?.let { attente.addFirst(it.copy(depuis = maintenant)) }
    enCours = null
    attente.addFirst(message)
  }

  fun occupee(maintenant: Long) = enCours != null && maintenant - debut < SECOURS_MS

  fun suivant(maintenant: Long): String? {
    attente.removeAll { (maintenant - it.depuis > it.parole.attenteMs).also { perimee -> if (perimee) noter("perimee", it) } }
    debut = maintenant
    enCours = null
    while (attente.isNotEmpty()) {
      val message = attente.removeFirst()
      val texte = message.texte()
      noter(if (texte == null) "inutile" else "dite", message)
      if (texte == null) continue
      enCours = message
      return texte
    }
    return null
  }

  fun reporter() {
    enCours?.let {
      noter("reportee", it)
      attente.addFirst(it)
    }
    enCours = null
  }

  fun finir() {
    enCours?.let { noter("finie", it) }
    enCours = null
  }

  fun vider() {
    attente.clear()
    enCours = null
  }
}
