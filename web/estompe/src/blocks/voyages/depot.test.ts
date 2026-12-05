import { afterEach, describe, expect, it } from 'vitest'
import { CLE_INDEX, depotMemoire, ecrireIndex, feuillesHorsLigne, indexAvec, indexSans, lireIndex } from './depot'
import { voyageEssai } from './essais'

describe('dépôt hors ligne', () => {
  afterEach(() => localStorage.clear())

  it('garde des copies indépendantes', async () => {
    const d = depotMemoire()
    const v = { ...voyageEssai, garde_at: '2026-06-12T17:00:00Z' }
    await d.enregistrer(v)
    v.titre = 'changé'
    expect((await d.lire(voyageEssai.id))?.titre).toBe('Lyon → Biarritz')
    expect(await d.tous()).toHaveLength(1)
    await d.supprimer(voyageEssai.id)
    expect(await d.lire(voyageEssai.id)).toBeNull()
  })

  it('tient un index par compte, plus récent d’abord, limité à 50', () => {
    let i = indexAvec(null, 'moi', { id: 'a', titre: 'A', garde_at: '1' })
    i = indexAvec(i, 'moi', { id: 'b', titre: 'B', garde_at: '2' })
    i = indexAvec(i, 'moi', { id: 'a', titre: 'A2', garde_at: '3' })
    expect(i.voyages.map((v) => v.titre)).toEqual(['A2', 'B'])
    expect(indexAvec(i, 'autre', { id: 'c', titre: 'C', garde_at: '4' }).voyages.map((v) => v.id)).toEqual(['c'])
    for (let n = 0; n < 60; n++) i = indexAvec(i, 'moi', { id: `x${n}`, titre: '', garde_at: '' })
    expect(i.voyages).toHaveLength(50)
    expect(indexSans(i, 'x59')?.voyages).toHaveLength(49)
  })

  it('lit et écrit l’index du localStorage, et l’efface vide', () => {
    expect(lireIndex()).toBeNull()
    ecrireIndex({ compte: 'moi', voyages: [{ id: 'a', titre: 'A', garde_at: '1' }] })
    expect(feuillesHorsLigne()).toEqual([{ id: 'a', titre: 'A', garde_at: '1' }])
    ecrireIndex({ compte: 'moi', voyages: [] })
    expect(localStorage.getItem(CLE_INDEX)).toBeNull()
    localStorage.setItem(CLE_INDEX, '{pas du json')
    expect(lireIndex()).toBeNull()
  })
})
