import type { CastDriver, CastStatus } from '../../../../web/estompe/src/sections/entracte/films'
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
  appareil: () => nativeBridge()?.castAppareil?.(),
  commande: (op, secondes = 0) => nativeBridge()?.castCommande?.(op, secondes),
  ecouter: (f) => { ecouteurs.add(f); return () => { ecouteurs.delete(f) } },
}
