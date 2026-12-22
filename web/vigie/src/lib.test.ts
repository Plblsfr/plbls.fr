import { expect, test } from 'vitest'
import { calendrier, disponibilite, dureeTexte, JOURS, parGroupe } from './lib'

test('le calendrier couvre 90 jours et garde les jours sans mesure vides', () => {
  const c = calendrier('2026-03-30', [{ date: '2026-03-29', total: 10, ok: 9, latency_ms: 50 }])
  expect(c).toHaveLength(JOURS)
  expect(c[0].date).toBe('2025-12-31')
  expect(c.at(-1)).toEqual({ date: '2026-03-30', total: 0, ok: 0, latency_ms: null })
  expect(c.at(-2)?.ok).toBe(9)
})

test('la disponibilité n’arrondit jamais une panne à 100 %', () => {
  expect(disponibilite([])).toBe('–')
  expect(disponibilite([{ total: 100, ok: 100 }])).toBe('100 %')
  expect(disponibilite([{ total: 100_000, ok: 99_999 }])).toBe('99,99 %')
  expect(disponibilite([{ total: 3, ok: 0 }])).toBe('0 %')
})

test('durées', () => {
  expect(dureeTexte(20_000)).toBe('moins d’une minute')
  expect(dureeTexte(12 * 60_000)).toBe('12 min')
  expect(dureeTexte(125 * 60_000)).toBe('2 h 5 min')
  expect(dureeTexte(50 * 3_600_000)).toBe('2 j 2 h')
})

test('les groupes gardent l’ordre reçu', () => {
  expect(parGroupe([{ group: '' }, { group: 'A' }, { group: 'A' }]).map((g) => [g.nom, g.liste.length])).toEqual([['', 1], ['A', 2]])
})
