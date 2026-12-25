import { describe, expect, it } from 'vitest'
import { lignesATraiter, type Attentes } from './atraiter.svelte'

const rien: Attentes = { films: [], problemes: 0, signalements: [], pannes: [], demandes: [] }

describe('à traiter', () => {
  it('ne montre rien quand rien n\'attend', () => expect(lignesATraiter(rien)).toEqual([]))

  it('ouvre chaque élément lui-même, la personne bloquée d\'abord', () => {
    const l = lignesATraiter({
      films: [{ title: 'Dune' }, { title: 'Alien' }] as Attentes['films'],
      problemes: 3,
      signalements: [{ id: 'r1', author: 'Léa', title: 'Le son grésille' }] as Attentes['signalements'],
      pannes: [{ id: 4, name: 'Ancien NAS' }] as Attentes['pannes'],
      demandes: [{ id: '1', sub: 'kc mallory', service: 'estompe', name: 'Mallory' }, { id: '2', sub: 'kc-nino', service: 'pellicule', name: 'Nino' }] as Attentes['demandes'],
    })
    expect(l.map((x) => [x.texte, x.href])).toEqual([
      ['Mallory ne peut pas entrer', '#/admin/acces?compte=kc%20mallory'],
      ['Nino demande l\'accès à Pellicule', '#/admin/acces?compte=kc-nino'],
      ['Ancien NAS ne répond plus', '#/admin/vigie?surveillance=4'],
      ['Signalement de Léa', '#/admin/reports?signalement=r1'],
      ['2 films ou séries demandés', '#/films/admin'],
      ['Régie a 3 problèmes', '#/regie'],
    ])
  })
})
