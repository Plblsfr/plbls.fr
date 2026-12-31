import { describe, expect, it } from 'vitest'
import { lignesATraiter, phraseAccueil, type Attentes } from './atraiter.svelte'

const rien: Attentes = { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] }

describe('à traiter', () => {
  it('ne montre rien quand rien n’attend', () => {
    expect(lignesATraiter(rien)).toEqual([])
    expect(phraseAccueil(0)).toBe('Tout va bien')
    expect(phraseAccueil(1)).toBe('1 chose attend ta réponse')
  })

  it('ouvre chaque élément lui-même, la personne bloquée d’abord', () => {
    const date = '2026-12-28T10:00:00Z'
    const l = lignesATraiter({
      ...rien,
      reports: [{ id: 'r1', author: 'Léa', title: 'Le son grésille', category: 'vocal' }] as Attentes['reports'],
      requests: [{ id: 'f1', kind: 'movie', seasons: null, title: 'Le Règne', year: 2023, requesters: [{ name: 'Chloé', joined_at: date }] }] as unknown as Attentes['requests'],
      monitors: [{ id: 4, name: 'Ancien NAS', since: date }] as Attentes['monitors'],
      alerts: [{ id: 7, title: '38 mots de passe refusés', detail: 'Une seule adresse', since: date }] as Attentes['alerts'],
      access: [{ id: '1', sub: 'kc mallory', permission: 'estompe:access', name: 'Mallory', created_at: date }, { id: '2', sub: 'kc-nino', permission: 'pellicule:access', name: 'Nino', created_at: date }] as Attentes['access'],
    })
    expect(l.map((x) => [x.texte, x.href])).toEqual([
      ['Mallory voudrait entrer dans Plbls', '#/personnes/comptes/kc%20mallory'],
      ['Nino demande l\'accès à Pellicule', '#/personnes/comptes/kc-nino'],
      ['38 mots de passe refusés', '#/securite'],
      ['Ancien NAS ne répond plus', '#/machines/surveillances?surveillance=4'],
      ['Le Règne (2023)', '#/entracte/demandes'],
      ['Le son grésille', '#/personnes/retours?signalement=r1'],
    ])
  })
})
