import { describe, expect, it } from 'vitest'
import { charge, INTERVALLE_MS, suiviAndroid } from './telechargements'

describe('suivi des téléchargements Android', () => {
  it('borne le pourcentage', () => {
    expect(JSON.parse(charge({ titre: 'Film', avancement: 1.4, restants: 1 }))).toEqual({ titre: 'Film', pourcent: 100, restants: 1 })
    expect(JSON.parse(charge({ titre: 'Film', avancement: 0.426, restants: 2 })).pourcent).toBe(42)
  })

  it('limite les mises à jour et arrête le service une seule fois', () => {
    const appels: string[] = []
    let t = 0
    const s = suiviAndroid(() => ({ downloadsUpdate: (j) => appels.push(j), downloadsStop: () => appels.push('stop') }), () => t)
    s.suivre({ titre: 'A', avancement: 0.1, restants: 1 })
    s.suivre({ titre: 'A', avancement: 0.2, restants: 1 })
    t += INTERVALLE_MS
    s.suivre({ titre: 'A', avancement: 0.2, restants: 1 })
    s.suivre(null)
    s.suivre(null)
    expect(appels).toHaveLength(3)
    expect(appels[2]).toBe('stop')
  })

  it('ne fait rien sans pont natif', () => {
    expect(() => suiviAndroid(() => undefined).suivre({ titre: 'A', avancement: 0, restants: 1 })).not.toThrow()
  })
})
