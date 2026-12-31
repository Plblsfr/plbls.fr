import type { CastDriver, CastStatus } from '../../../../web/socle/lecture/films'
import { nativeBridge } from './bridge'

const ecouteurs = new Set<(s: CastStatus) => void>()
;(window as unknown as { estompeCast: (s: CastStatus) => void }).estompeCast = (s) => { for (const f of ecouteurs) f(s) }

export const castAndroid: CastDriver = {
  disponible: () => !!nativeBridge()?.castDisponible?.(),
  etat: () => {
    const e = nativeBridge()?.castEtat?.()
    return e === 'connecting' || e === 'connected' ? e : 'disconnected'
  },
  diffuser: (m) => nativeBridge()?.castDemarrer?.(JSON.stringify(m)),
  choisir: (id) => nativeBridge()?.castChoisir?.(id),
  fermer: () => nativeBridge()?.castFermer?.(),
  appareil: () => nativeBridge()?.castAppareil?.(),
  commande: (op, secondes = 0) => nativeBridge()?.castCommande?.(op, secondes),
  ecouter: (f) => { ecouteurs.add(f); return () => { ecouteurs.delete(f) } },
}
