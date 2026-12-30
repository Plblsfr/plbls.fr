import { describe, expect, it } from 'vitest'
import { tailleApercu } from './apercu'

describe('tailleApercu', () => {
  it('réduit le plus grand côté et garde les proportions', () => {
    expect(tailleApercu(1920, 1080)).toEqual({ width: 480, height: 270 })
    expect(tailleApercu(1080, 1920)).toEqual({ width: 270, height: 480 })
  })
  it("n'agrandit jamais une petite source", () => {
    expect(tailleApercu(320, 200)).toEqual({ width: 320, height: 200 })
  })
  it('refuse une vidéo sans dimensions', () => {
    expect(tailleApercu(0, 1080)).toBeNull()
    expect(tailleApercu(Number.NaN, 10)).toBeNull()
  })
})
