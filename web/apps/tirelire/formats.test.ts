import { describe, expect, it } from 'vitest'
import { ecartRond, euros, eurosRonds, intervalle, jourCourt, jourDeSemaine, leJour, moisLong, montant, pluriel, pourcent, sensDe } from './formats'

const n = (t: string) => t.replace(/[  ]/g, ' ')

describe('formats', () => {
  it('écrit les montants en centimes, au centime ou arrondis à l’euro', () => {
    expect(n(euros(123456))).toBe('1 234,56 €')
    expect(n(euros(-5))).toBe('−0,05 €')
    expect(n(eurosRonds(184_249))).toBe('1 842 €')
    expect(n(eurosRonds(184_250))).toBe('1 843 €')
    expect(n(eurosRonds(-1_200))).toBe('−12 €')
    expect(n(montant(1240, 'debit'))).toBe('12,40 €')
    expect(n(montant(1240, 'credit'))).toBe('+12,40 €')
    expect(() => euros(1.5)).toThrow(RangeError)
  })

  it('écrit un écart arrondi, égal quand il s’arrondit à zéro, et son sens', () => {
    expect(n(ecartRond(12_100))).toBe('+121 €')
    expect(n(ecartRond(-1_800))).toBe('−18 €')
    expect(ecartRond(40)).toBe('=')
    expect([sensDe(12_100), sensDe(-1_800), sensDe(-40)]).toEqual(['hausse', 'baisse', 'egal'])
  })

  it('écrit les parts, les dates et les pluriels', () => {
    expect(n(pourcent(2236))).toBe('22 %')
    expect(jourDeSemaine('2026-11-24')).toBe('Mardi 24')
    expect(jourDeSemaine('2026-11-01')).toBe('Dimanche 1er')
    expect(jourCourt('2026-11-18')).toBe('Mer. 18 nov.')
    expect(leJour('2026-12-05')).toBe('5 déc.')
    expect(moisLong('2026-11-15')).toBe('Novembre 2026')
    expect(intervalle('2026-10-31', '2026-11-26')).toBe('Du 31 oct. au 26 nov. 2026')
    expect(intervalle('2025-12-31', '2026-01-30')).toBe('Du 31 déc. 2025 au 30 janv. 2026')
    expect(jourDeSemaine('2026-02-30')).toBe('2026-02-30')
    expect(pluriel(1, 'opération', 'opérations')).toBe('1 opération')
    expect(n(pluriel(1200, 'opération', 'opérations'))).toBe('1 200 opérations')
  })
})
