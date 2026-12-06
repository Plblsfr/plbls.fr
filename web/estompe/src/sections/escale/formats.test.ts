import { describe, expect, it } from 'vitest'
import { centimesDe, duree, euros, heure, km, local, milliemesDe, periode, prixLitre, saisieEuros, vers } from './formats'

const n = (s: string) => s.replace(/\u00a0/g, ' ')

describe('formats', () => {
  it('écrit distances, durées et montants du contrat', () => {
    expect(n(km(812345))).toBe('812 km')
    expect(n(km(1430000))).toBe('1 430 km')
    expect(n(duree(38400))).toBe('10 h 40')
    expect(n(duree(7200))).toBe('2 h')
    expect(n(duree(1500))).toBe('25 min')
    expect(n(euros(12422))).toBe('124,22 €')
    expect(n(prixLitre(1508))).toBe('1,508 €/L')
  })

  it('lit les saisies en centimes et millièmes', () => {
    expect(centimesDe('92,50 €')).toBe(9250)
    expect(centimesDe('')).toBeNull()
    expect(centimesDe('abc')).toBeNaN()
    expect(milliemesDe('1,659')).toBe(1659)
    expect(n(saisieEuros(9250))).toBe('92,50')
    expect(n(saisieEuros(9000))).toBe('90')
  })

  it('passe de l’heure de Paris à l’UTC, été comme hiver', () => {
    expect(vers('2026-06-13T08:00')).toBe('2026-06-13T06:00:00Z')
    expect(vers('2026-12-20T08:00')).toBe('2026-12-20T07:00:00Z')
    expect(vers('n’importe quoi')).toBe('')
    expect(local('2026-06-13T06:00:00Z')).toBe('2026-06-13T08:00')
    expect(heure('2026-06-13T06:00:00Z')).toBe('08:00')
  })

  it('résume une période', () => {
    expect(n(periode('2026-06-13T06:00:00Z', '2026-06-14T15:00:00Z'))).toBe('13 – 14 juin')
    expect(n(periode('2026-06-30T06:00:00Z', '2026-07-01T15:00:00Z'))).toBe('30 juin – 1 juil.')
    expect(periode(null, null)).toBe('')
  })
})
