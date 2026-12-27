import type { DicteeLocale } from '../../../../../web/estompe/src/lib/platform'
import { canal, invoke } from './tauri'

interface Evenement { type: 'partiel' | 'final' | 'erreur'; texte: string }

export const dicteeTauri: DicteeLocale = {
  etat: () => invoke('dictee_etat'),
  installer: async (avancer) => invoke('dictee_installer', { canal: await canal(avancer) }),
  annuler: () => invoke('dictee_annuler'),
  supprimer: () => invoke('dictee_supprimer'),
  async ouvrir(recevoir, perdu) {
    const evenements = await canal<Evenement>((e) => (e.type === 'erreur' ? perdu() : recevoir(e.texte, e.type === 'final')))
    const session = await invoke<number>('dictee_commencer', { canal: evenements })
    let suite: Promise<unknown> = Promise.resolve()
    const dire = (cmd: string, args = {}) => { suite = suite.then(() => invoke(cmd, { session, ...args })).catch(perdu) }
    return {
      ajouter: (son) => dire('dictee_ajouter', { son: btoa(String.fromCharCode(...new Uint8Array(son))) }),
      terminer: () => dire('dictee_terminer'),
      abandonner: () => void invoke('dictee_abandonner', { session }).catch(() => {}),
    }
  },
}
