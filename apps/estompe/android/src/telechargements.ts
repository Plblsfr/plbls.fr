import type { Platform } from '../../../../web/estompe/src/lib/platform'
import { nativeBridge } from './bridge'

type Suivi = NonNullable<Platform['telechargements']>
export type EtatSuivi = Parameters<Suivi['suivre']>[0]
export interface PontTelechargements { downloadsUpdate(json: string): void; downloadsStop(): void }

export const INTERVALLE_MS = 1000

export function charge(e: NonNullable<EtatSuivi>) {
  return JSON.stringify({ titre: e.titre, pourcent: Math.max(0, Math.min(100, Math.floor(e.avancement * 100))), restants: e.restants })
}

export function suiviAndroid(pont: () => PontTelechargements | undefined, maintenant = () => Date.now()): Suivi {
  let dernier = ''
  let quand = 0
  let actif = false
  return {
    suivre(e) {
      const p = pont()
      if (!p) return
      if (!e) {
        if (actif) p.downloadsStop()
        actif = false
        dernier = ''
        return
      }
      const json = charge(e)
      if (json === dernier || (actif && maintenant() - quand < INTERVALLE_MS)) return
      dernier = json
      quand = maintenant()
      actif = true
      p.downloadsUpdate(json)
    },
  }
}

export const telechargements = suiviAndroid(() => { const b = nativeBridge(); return b?.downloadsUpdate ? (b as PontTelechargements) : undefined })
