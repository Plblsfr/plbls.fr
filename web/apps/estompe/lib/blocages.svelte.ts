import { confirmer } from '@plbls/ui-svelte'
import { config } from '../../../socle/lib/config'
import { isBot } from '../../../socle/lib/format'
import { notify } from '../../../socle/lib/ui'
import { api } from './api'
import { signalerNav, type MessageSignale } from './signaler.svelte'

interface Action { label: string; danger?: boolean; sep?: boolean; run: () => void }

class Blocages {
  liste = $state<Record<string, string>>({})

  a = (id: string) => id in this.liste

  async charger() {
    const lues = await api.blockedUsers().catch(() => null)
    if (lues) this.liste = Object.fromEntries(lues.map((p) => [p.id, p.pseudo]))
  }

  appliquer(id: string, pseudo: string, bloque: boolean) {
    if (bloque) this.liste[id] = pseudo
    else delete this.liste[id]
  }

  async bloquer(id: string, pseudo: string) {
    try {
      await api.blockUser(id)
      this.appliquer(id, pseudo, true)
      notify.ok('Personne bloquée')
    } catch (e) {
      notify.error(e, 'Blocage impossible')
    }
  }

  async demander(id: string, pseudo: string) {
    if (await confirmer({ titre: `Bloquer ${pseudo} ?`, message: 'Vous ne pourrez plus vous écrire en privé. Ses messages seront cachés dans les salons, et tu ne recevras plus ses mentions ni ses notifications. La personne n’est pas prévenue.', action: 'Bloquer', destructif: true })) await this.bloquer(id, pseudo)
  }

  async debloquer(id: string) {
    try {
      await api.unblockUser(id)
      this.appliquer(id, '', false)
    } catch (e) {
      notify.error(e, 'Déblocage impossible')
    }
  }
}

export const blocages = new Blocages()

export const actionsPersonne = (id: string, pseudo: string, moi: string, message?: MessageSignale): Action[] => id === moi || isBot(id) ? [] : [
  ...(config.taniereApiUrl ? [{ label: message ? 'Signaler ce message' : 'Signaler', sep: true, run: () => (signalerNav.open = { id, pseudo, message }) }] : []),
  blocages.a(id)
    ? { label: `Débloquer ${pseudo}`, sep: !config.taniereApiUrl, run: () => void blocages.debloquer(id) }
    : { label: `Bloquer ${pseudo}`, danger: true, sep: !config.taniereApiUrl, run: () => void blocages.demander(id, pseudo) },
]
