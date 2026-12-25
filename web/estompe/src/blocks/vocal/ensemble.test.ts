import { describe, expect, it, vi } from 'vitest'
import { activites, menuEnsemble } from './ensemble'

const base = { regarde: false, ecoute: false, dessine: false, peutDessiner: true, peutPartager: true, sansPartage: false, lancer: vi.fn(), dessiner: vi.fn() }

describe('faire ensemble', () => {
  it('propose les trois activités, sans celles déjà en cours', () => {
    expect(activites(base).map((a) => a.nom)).toEqual(['Regarder ensemble', 'Écouter ensemble', 'Dessiner ensemble'])
    expect(activites({ ...base, ecoute: true, dessine: true }).map((a) => a.nom)).toEqual(['Regarder ensemble'])
    expect(activites({ ...base, peutDessiner: false }).map((a) => a.cle)).toEqual(['watch', 'music'])
  })

  it('lance la bonne activité', () => {
    const [regarder, ecouter, dessiner] = menuEnsemble(base)
    regarder.run?.()
    ecouter.run?.()
    dessiner.run?.()
    expect(base.lancer.mock.calls).toEqual([['watch'], ['music']])
    expect(base.dessiner).toHaveBeenCalledOnce()
  })

  it('dit où partager son écran quand l’appareil ne sait pas le faire', () => {
    const partage = menuEnsemble({ ...base, sansPartage: true }).at(-1)
    expect(partage).toMatchObject({ label: 'Partager ton écran', aide: 'Se fait depuis un ordinateur', inactif: true })
    expect(menuEnsemble({ ...base, sansPartage: true, peutPartager: false })).toHaveLength(3)
  })
})
