import { describe, expect, it } from 'vitest'
import { duree, octets, pluriel } from './format'

describe('octets', () => {
  it('écrit la taille en unités binaires, à la française', () => {
    expect([octets(0), octets(12), octets(1536), octets(50 * 1024), octets(3.5 * 1024 ** 2), octets(250 * 1024 ** 3), octets(3 * 1024 ** 4)]).toEqual(['0 o', '12 o', '1,5 Ko', '50 Ko', '3,5 Mo', '250 Go', '3 To'])
  })

  it('accepte la base décimale des disques', () => {
    expect([octets(1_500_000_000, 1000), octets(200_000_000_000, 1000)]).toEqual(['1,5 Go', '200 Go'])
  })

  it('ne dit rien d\'une taille absente ou invalide', () => {
    expect([octets(null), octets(undefined), octets(-1), octets(Number.NaN)]).toEqual(['', '', '', ''])
  })
})

describe('duree', () => {
  it('écrit les secondes, les minutes:secondes puis les heures', () => {
    expect([5, 65, 3725, -3].map(duree)).toEqual(['5 s', '1:05', '1 h 02', '0 s'])
  })
})

describe('pluriel', () => {
  it('accorde à partir de deux', () => {
    expect([pluriel(0, 'compte'), pluriel(1, 'compte'), pluriel(2, 'compte'), pluriel(1200, 'cheval', 'chevaux')]).toEqual(['0 compte', '1 compte', '2 comptes', '1 200 chevaux'])
  })
})
