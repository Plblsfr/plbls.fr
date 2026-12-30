import { describe, expect, it } from 'vitest'
import { placeCard } from './profile.svelte'
import { cropRect } from '../blocks/avatars/avatars.svelte'

describe('carte de profil et recadrage', () => {
  it('place la carte à droite du clic, ou à gauche près du bord, toujours dans la fenêtre', () => {
    expect(placeCard({ x: 100, y: 300 }, 372, 400, 1200, 800)).toEqual({ left: 112, top: 276 })
    expect(placeCard({ x: 1100, y: 700 }, 372, 400, 1200, 800)).toEqual({ left: 716, top: 392 })
  })
  it('recadre au centre par défaut, et selon le zoom et le déplacement', () => {
    expect(cropRect(400, 200)).toEqual({ sx: 100, sy: 0, size: 200 })
    expect(cropRect(400, 200, { zoom: 2, x: -1, y: 1 })).toEqual({ sx: 0, sy: 100, size: 100 })
    expect(cropRect(400, 200, { zoom: 2, x: 1, y: 0 })).toEqual({ sx: 300, sy: 50, size: 100 })
  })
})
