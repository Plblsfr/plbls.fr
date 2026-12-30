import { describe, expect, it } from 'vitest'
import { decomposer, enOctets } from './limites'

describe('saisie des limites de stockage', () => {
  it('affiche une limite dans la plus grande unité exacte', () => {
    expect(decomposer(256 << 10)).toEqual({ valeur: '256', unite: 'Ko' })
    expect(decomposer(10 << 20)).toEqual({ valeur: '10', unite: 'Mo' })
    expect(decomposer(3 << 29)).toEqual({ valeur: '1,5', unite: 'Go' })
    expect(decomposer(20 * 2 ** 40)).toEqual({ valeur: '20', unite: 'To' })
    expect(decomposer((10 << 20) + 1)).toEqual({ valeur: '10240', unite: 'Ko' })
  })

  it('rend la saisie en octets', () => {
    expect(enOctets('64', 'Ko')).toBe(64 << 10)
    expect(enOctets(' 1,5 ', 'Go')).toBe(3 << 29)
    expect(enOctets('2.25', 'Mo')).toBe(2.25 * (1 << 20))
    for (const v of ['', '0', '-1', 'abc', '1e3', '1,2,3']) expect(enOctets(v, 'Mo'), v).toBeNull()
  })
})
