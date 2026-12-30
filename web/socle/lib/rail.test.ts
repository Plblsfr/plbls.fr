import { describe, expect, it, vi } from 'vitest'
import '../../plbls/src/services'
import { parseHash } from './route.svelte'
import { servicesNav, titrePage } from '../../plbls/src/lib/servicesnav'
import { app } from '../../apps/estompe/lib/store.svelte'
import { animerRail, MODES_NAV, modeNav, type DocTransition } from './rail'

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
    expect(MODES_NAV).toEqual(['classique', 'arbre', 'espaces'])
    for (const m of ['classique', 'arbre', 'espaces']) expect(modeNav(m)).toBe(m)
  })
  it('ramène la navigation retirée à la navigation classique', () => {
    expect(modeNav('lanceur')).toBe('classique')
  })
  it('revient à la navigation classique pour une valeur inconnue ou absente', () => {
    expect(modeNav('onglets')).toBe('classique')
    expect(modeNav(undefined)).toBe('classique')
  })
})

describe('servicesNav', () => {
  it('place les discussions en premier, active dans la messagerie seulement', () => {
    for (const hash of ['', '#/dm/a', '#/s/b/c']) expect(servicesNav(parseHash(hash))[0]).toMatchObject({ id: 'estompe', label: 'Discussions', icon: 'estompe', href: '#/', actif: true })
    expect(servicesNav(parseHash('#/films'))[0].actif).toBe(false)
  })
})

describe('titrePage', () => {
  it('nomme la page ouverte, avec les mentions', () => {
    expect(titrePage(parseHash(''))).toBe('Accueil · Plbls')
    expect(titrePage(parseHash('#/dm/a'), 3)).toBe('(3) Discussions · Plbls')
    app.dms = [{ id: 'a', other: { id: 'u', pseudo: 'Nora' } }] as typeof app.dms
    expect(titrePage(parseHash('#/dm/a'), 3)).toBe('(3) Nora · Plbls')
    app.dms = []
  })
})
