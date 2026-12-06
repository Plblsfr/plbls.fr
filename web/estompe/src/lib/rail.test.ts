import { describe, expect, it, vi } from 'vitest'
import { animerRail, basculerEpingle, basculerRail, contexteNav, modeNav, RAIL_DEFAUT, railReplie, servicesDuRail, type DocTransition } from './rail'

const tout = { films: true, musique: true, regie: true, stats: true, tirelire: true, griffon: true, voyages: true, admin: true }

describe('contexteNav', () => {
  it('range les services ouverts côté service', () => {
    for (const r of ['films', 'musique', 'regie', 'stats', 'tirelire', 'griffon', 'voyages', 'admin']) expect(contexteNav(r, tout)).toBe('service')
  })
  it('range messages, serveurs et espaces de plateforme côté messagerie', () => {
    for (const r of ['home', 'dm', 'channel', 'join', 'space']) expect(contexteNav(r, tout)).toBe('messagerie')
  })
  it('traite un service fermé comme la messagerie', () => {
    expect(contexteNav('films', { ...tout, films: false })).toBe('messagerie')
    expect(contexteNav('voyages', { ...tout, voyages: false })).toBe('messagerie')
  })
})

describe('basculerRail', () => {
  it('déplie dans les services et replie dans la messagerie par défaut', () => {
    expect(RAIL_DEFAUT).toEqual({ service: false, messagerie: true })
  })
  it('ne change que le contexte demandé', () => {
    expect(basculerRail(RAIL_DEFAUT, 'messagerie')).toEqual({ service: false, messagerie: false })
    expect(basculerRail(RAIL_DEFAUT, 'service')).toEqual({ service: true, messagerie: true })
  })
})

describe('railReplie', () => {
  it('suit le choix enregistré pour le contexte sur grand écran', () => {
    expect(railReplie({ service: true, messagerie: false }, 'service', false)).toBe(true)
    expect(railReplie({ service: true, messagerie: false }, 'messagerie', false)).toBe(false)
  })
  it('replie dans la messagerie et déplie dans les services sur petit écran, quel que soit le choix', () => {
    expect(railReplie({ service: true, messagerie: false }, 'messagerie', true)).toBe(true)
    expect(railReplie({ service: true, messagerie: false }, 'service', true)).toBe(false)
  })
  it('déplie l’arbre dans le tiroir sur petit écran, et suit le choix enregistré sur grand écran', () => {
    expect(railReplie({ service: false, messagerie: true }, 'messagerie', true, 'arbre')).toBe(false)
    expect(railReplie({ service: false, messagerie: true }, 'messagerie', false, 'arbre')).toBe(true)
    expect(railReplie({ service: false, messagerie: false }, 'messagerie', true, 'lanceur')).toBe(true)
  })
})

describe('animerRail', () => {
  const doc = (avec: boolean) => {
    const d: DocTransition = { documentElement: { dataset: {} } }
    if (avec) d.startViewTransition = vi.fn((maj: () => Promise<void>) => ({ finished: maj() }))
    return d
  }

  it('applique tout de suite sans View Transitions', async () => {
    const d = doc(false)
    const maj = vi.fn(async () => {})
    await animerRail(d, false, maj)
    expect(maj).toHaveBeenCalledOnce()
    expect(d.documentElement.dataset.railAnim).toBeUndefined()
  })

  it('applique tout de suite quand le mouvement est réduit', async () => {
    const d = doc(true)
    const maj = vi.fn(async () => {})
    await animerRail(d, true, maj)
    expect(maj).toHaveBeenCalledOnce()
    expect(d.startViewTransition).not.toHaveBeenCalled()
  })

  it('nomme le rail le temps de la transition puis retire le marqueur', async () => {
    const d = doc(true)
    let pendant: string | undefined
    const fin = animerRail(d, false, async () => { pendant = d.documentElement.dataset.railAnim })
    expect(d.startViewTransition).toHaveBeenCalledOnce()
    await fin
    expect(pendant).toBe('')
    expect(d.documentElement.dataset.railAnim).toBeUndefined()
  })

  it('retire le marqueur même si la transition est abandonnée', async () => {
    const d: DocTransition = { documentElement: { dataset: {} }, startViewTransition: () => ({ finished: Promise.reject(new Error('sautée')) }) }
    await animerRail(d, false, async () => {})
    expect(d.documentElement.dataset.railAnim).toBeUndefined()
  })
})

describe('modeNav', () => {
  it('garde un mode connu', () => {
    for (const m of ['classique', 'lanceur', 'espaces', 'arbre']) expect(modeNav(m)).toBe(m)
  })
  it('revient à la navigation classique pour une valeur inconnue ou absente', () => {
    expect(modeNav('onglets')).toBe('classique')
    expect(modeNav(undefined)).toBe('classique')
  })
})

describe('basculerEpingle', () => {
  it('ajoute un service à la fin des épingles', () => {
    expect(basculerEpingle(['films'], 'musique')).toEqual(['films', 'musique'])
  })
  it('retire un service déjà épinglé sans toucher aux autres', () => {
    expect(basculerEpingle(['films', 'musique', 'stats'], 'musique')).toEqual(['films', 'stats'])
  })
})

describe('servicesDuRail', () => {
  const services = [{ id: 'films', actif: false }, { id: 'musique', actif: false }, { id: 'stats', actif: true }, { id: 'griffon', actif: false }]
  it('montre les services épinglés et celui ouvert, dans l’ordre des services', () => {
    expect(servicesDuRail(services, ['griffon', 'films']).map((s) => s.id)).toEqual(['films', 'stats', 'griffon'])
  })
  it('ignore une épingle vers un service indisponible', () => {
    expect(servicesDuRail(services, ['regie']).map((s) => s.id)).toEqual(['stats'])
  })
})
