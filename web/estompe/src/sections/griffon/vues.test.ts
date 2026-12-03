import { describe, expect, it } from 'vitest'
import { hrefRecherche, lienActif, quand, requeteDe, vueDe } from './vues'

describe('vues de Griffon', () => {
  it('lit la vue depuis la route', () => {
    expect(vueDe()).toBe('accueil')
    expect(vueDe('note', 'x')).toBe('note')
    expect(vueDe('note')).toBe('accueil')
    expect(vueDe('corbeille')).toBe('corbeille')
    expect(vueDe('inconnue', 'x')).toBe('accueil')
    expect(lienActif('corbeille')).toBe('corbeille')
    expect(lienActif('note')).toBe('notes')
  })

  it('requête de recherche aller-retour', () => {
    const h = hrefRecherche('crêpes & lait', 'cuisine')
    expect(requeteDe(h.split('?')[1])).toEqual({ q: 'crêpes & lait', tag: 'cuisine' })
    expect(requeteDe()).toEqual({ q: '', tag: '' })
  })

  it('date relative', () => {
    const m = new Date('2026-12-02T15:00:00')
    expect(quand('2026-12-02T14:59:30', m)).toBe('à l’instant')
    expect(quand('2026-12-02T09:05:00', m)).toBe('09:05')
    expect(quand('2026-11-28T09:05:00', m)).toBe('28 nov.')
    expect(quand('2025-11-28T09:05:00', m)).toBe('28 nov. 2025')
    expect(quand('n’importe quoi', m)).toBe('')
  })
})
