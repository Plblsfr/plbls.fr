import { describe, expect, it } from 'vitest'
import { finitOuvert, intention } from './tiroirtactile'

describe('intention', () => {
  it('attend un vrai déplacement avant de choisir', () => {
    expect(intention(5, 2, false)).toBe('attendre')
  })

  it('suit le doigt vers la droite pour ouvrir, vers la gauche pour fermer', () => {
    expect(intention(20, 4, false)).toBe('suivre')
    expect(intention(-20, 4, false)).toBe('ignorer')
    expect(intention(-20, 4, true)).toBe('suivre')
    expect(intention(20, 4, true)).toBe('ignorer')
  })

  it('laisse le défilement vertical et les gestes en biais', () => {
    expect(intention(4, 30, false)).toBe('ignorer')
    expect(intention(20, 18, false)).toBe('ignorer')
  })
})

describe('finitOuvert', () => {
  it('un geste vif l’emporte sur la position', () => {
    expect(finitOuvert(0.2, 0.8)).toBe(true)
    expect(finitOuvert(0.8, -0.8)).toBe(false)
  })

  it('un geste lent rejoint le bord le plus proche', () => {
    expect(finitOuvert(0.4, 0.1)).toBe(false)
    expect(finitOuvert(0.6, -0.1)).toBe(true)
  })
})
