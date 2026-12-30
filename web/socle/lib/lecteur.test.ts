import { describe, expect, it } from 'vitest'
import { basculeSon, borne, pas, RACCOURCIS } from './lecteur'

describe('lecteur : position et son', () => {
  it('borne un déplacement au début et à la durée connue', () => {
    expect(borne(-5, 100)).toBe(0)
    expect(borne(150, 100)).toBe(100)
    expect(borne(40, 100)).toBe(40)
    expect(borne(400, 0)).toBe(400)
  })

  it('un pas de volume repart de 0 quand le son est coupé et coupe à 0', () => {
    expect(pas(100, false, -5)).toEqual({ volume: 95, muet: false })
    expect(pas(98, false, 5)).toEqual({ volume: 100, muet: false })
    expect(pas(60, true, 5)).toEqual({ volume: 5, muet: false })
    expect(pas(3, false, -5)).toEqual({ volume: 0, muet: true })
  })

  it('rétablir un son réglé à 0 le remet à 100', () => {
    expect(basculeSon(40, false)).toEqual({ volume: 40, muet: true })
    expect(basculeSon(40, true)).toEqual({ volume: 40, muet: false })
    expect(basculeSon(0, true)).toEqual({ volume: 100, muet: false })
  })

  it('le lecteur seul répond à tous les raccourcis', () => {
    expect([...RACCOURCIS].sort()).toEqual(['back', 'forward', 'fullscreen', 'louder', 'mute', 'quieter', 'skip', 'toggle'])
  })
})
