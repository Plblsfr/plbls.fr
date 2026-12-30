import { describe, expect, it } from 'vitest'
import type { Contenu, Source } from '../../../socle/registre'
import { chercheur, type Groupe } from './contenus'

const attendre = () => new Promise((r) => setTimeout(r))
const c = (titre: string, mots?: string): Contenu => ({ id: titre, titre, mots, ouvrir: () => {} })
const base = (id: string) => ({ id, titre: id, icone: 'notes' as const })

describe('chercheur', () => {
  it('une source en panne ou lente ne retarde pas les autres', async () => {
    const recus: Groupe[] = []
    let finir = (_: Contenu[]) => {}
    const depuis: Source[] = [
      { ...base('lente'), chercher: () => new Promise((ok) => { finir = ok }) },
      { ...base('panne'), lire: async () => { throw new Error('502') } },
      { ...base('voyages'), lire: async () => [c('Bretagne'), c('Vers Bordeaux', 'Paris Royan')] },
    ]
    const r = chercheur(depuis)
    expect(r.chercher('royan', (g) => recus.push(g))).toBe(3)
    await attendre()
    expect(recus.map((g) => [g.id, g.items.map((i) => i.titre)])).toEqual([['panne', []], ['voyages', ['Vers Bordeaux']]])
    finir([c('Royan')])
    await attendre()
    expect(r.ranger(recus).map((g) => g.id)).toEqual(['lente', 'panne', 'voyages'])
  })
  it('jette les réponses d’une recherche dépassée ou annulée', async () => {
    const attente: Record<string, (r: Contenu[]) => void> = {}
    const recus: string[] = []
    const r = chercheur([{ ...base('films'), chercher: (q) => new Promise((ok) => { attente[q] = ok }) }])
    r.chercher('pha', (g) => recus.push(g.q))
    r.chercher('phare', (g) => recus.push(g.q))
    attente.phare([c('Le Phare')])
    attente.pha([c('Philadelphia')])
    await attendre()
    expect(recus).toEqual(['phare'])
    r.chercher('lune', (g) => recus.push(g.q))
    r.annuler()
    attente.lune([c('Lune')])
    await attendre()
    expect(recus).toEqual(['phare'])
  })
  it('cinq résultats au plus, les débuts de titre d’abord, et une liste lue une seule fois', async () => {
    let lectures = 0
    let recu: Groupe | undefined
    const r = chercheur([{ ...base('albums'), lire: async () => { lectures++; return [c('Vers Lisbonne'), ...[1, 2, 3, 4, 5].map((n) => c(`Lisbonne ${n}`))] } }])
    r.chercher('lis', (g) => { recu = g })
    await attendre()
    r.chercher('lisb', (g) => { recu = g })
    await attendre()
    expect(recu?.items.map((i) => i.titre)).toEqual([1, 2, 3, 4, 5].map((n) => `Lisbonne ${n}`))
    expect(lectures).toBe(1)
  })
})
