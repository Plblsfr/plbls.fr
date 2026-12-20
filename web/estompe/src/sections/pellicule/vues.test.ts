import { describe, expect, it } from 'vitest'
import type { Media } from './api'
import { avant, joursRestants, lienActif, parJour, titreJour, vueDe } from './vues'

const m = (id: string, taken_at: string) => ({ id, taken_at }) as Media

describe('vues de Pellicule', () => {
  it('déduit la vue de l’adresse', () => {
    expect(vueDe()).toBe('photos')
    expect(vueDe('inconnue')).toBe('photos')
    expect(vueDe('corbeille')).toBe('corbeille')
    expect(vueDe('album')).toBe('albums')
    expect(vueDe('album', 'a1')).toBe('album')
    expect(lienActif('album')).toBe('albums')
  })

  it('groupe par jour local et titre les jours', () => {
    const jours = parJour([m('c', '2026-12-18T20:00:00'), m('b', '2026-12-18T08:00:00'), m('a', '2026-12-01T12:00:00')])
    expect(jours.map((j) => [j.cle, j.medias.length])).toEqual([['2026-12-18', 2], ['2026-12-01', 1]])
    const ici = new Date(2026, 11, 18, 10)
    expect(titreJour('2026-12-18', ici)).toBe('Aujourd’hui')
    expect(titreJour('2026-12-17', ici)).toBe('Hier')
    expect(titreJour('2026-12-01', ici)).toBe('Mardi 1 décembre')
    expect(titreJour('2025-07-14', ici)).toBe('Lundi 14 juillet 2025')
  })

  it('trie du plus récent au plus ancien et compte les jours de corbeille', () => {
    expect([m('a', '2026-01-01'), m('c', '2026-02-01'), m('b', '2026-02-01')].sort(avant).map((x) => x.id)).toEqual(['c', 'b', 'a'])
    expect(joursRestants('2026-12-01T00:00:00Z', 30, Date.parse('2026-12-18T00:00:00Z'))).toBe(13)
    expect(joursRestants('2026-01-01T00:00:00Z', 30, Date.parse('2026-12-18T00:00:00Z'))).toBe(0)
  })
})
