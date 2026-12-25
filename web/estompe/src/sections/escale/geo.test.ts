import { describe, expect, it } from 'vitest'
import { placeLibre } from './geo'

const boite = (left: number, top: number, largeur: number, hauteur: number) => ({ left, top, right: left + largeur, bottom: top + hauteur })

describe('place libre sur la carte', () => {
  it('compte la colonne à gauche, le ruban en bas et les outils sur ordinateur', () => {
    expect(placeLibre(boite(200, 60, 1200, 800), { panneau: boite(216, 76, 380, 500), ruban: boite(216, 660, 1168, 184), outils: boite(1000, 76, 384, 44), zoom: boite(1340, 136, 44, 88) }))
      .toEqual({ top: 96, right: 96, bottom: 236, left: 432 })
  })

  it('compte la feuille du bas sur téléphone et ignore ce qui est masqué', () => {
    expect(placeLibre(boite(0, 60, 390, 780), { panneau: boite(0, 400, 390, 440), ruban: boite(0, 0, 0, 0), outils: boite(10, 70, 370, 44) }))
      .toEqual({ top: 90, right: 36, bottom: 476, left: 36 })
  })

  it('garde toujours un peu de place au trajet', () => {
    const m = placeLibre(boite(0, 0, 320, 300), { panneau: boite(0, 60, 320, 240), outils: boite(0, 0, 320, 50) })
    expect(m.top + m.bottom).toBeLessThanOrEqual(300 - 36)
  })
})
