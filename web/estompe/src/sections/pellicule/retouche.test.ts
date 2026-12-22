import { describe, expect, it } from 'vitest'
import { CADRE_PLEIN, type Cadre } from './editeur/modele'
import { filtreCss, nettoyer, tournerCadre } from './retouche'

describe('retouche de Pellicule', () => {
  it('traduit les réglages en filtre CSS', () => {
    expect(filtreCss(null)).toBe('')
    expect(filtreCss({ brightness: 20, saturation: -100, filter: 'bw' })).toBe('brightness(1.1) saturate(0) grayscale(1)')
  })

  it('fait suivre le cadre à la rotation', () => {
    const c: Cadre = [0.1, 0.2, 0.3, 0.4]
    expect(tournerCadre(c).map((v) => +v.toFixed(6))).toEqual([0.4, 0.1, 0.4, 0.3])
    expect(tournerCadre(tournerCadre(tournerCadre(tournerCadre(c)))).map((v) => +v.toFixed(6))).toEqual(c)
    expect(tournerCadre(CADRE_PLEIN)).toEqual(CADRE_PLEIN)
  })

  it('ramène une retouche neutre à null', () => {
    expect(nettoyer({ crop: CADRE_PLEIN, brightness: 0 })).toBeNull()
    expect(nettoyer({ crop: [0.123456, 0, 0.5, 1], contrast: 5 })).toEqual({ crop: [0.1234, 0, 0.5, 1], contrast: 5 })
  })
})
