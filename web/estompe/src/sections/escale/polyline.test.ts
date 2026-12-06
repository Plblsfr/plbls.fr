import { describe, expect, it } from 'vitest'
import { cheminSvg, decoderPolyline6, encoderPolyline6, projeterSvg, simplifier } from './polyline'

describe('polyline6', () => {
  const points = [{ lat: 45.764043, lon: 4.835659 }, { lat: 45.777222, lon: 3.087025 }, { lat: 43.483152, lon: -1.558626 }]

  it('décode ce qu’il encode, au millionième près', () => {
    const lus = decoderPolyline6(encoderPolyline6(points))
    expect(lus).toHaveLength(3)
    lus.forEach((p, i) => { expect(p.lat).toBeCloseTo(points[i].lat, 6); expect(p.lon).toBeCloseTo(points[i].lon, 6) })
  })

  it('lit un point connu en précision 6', () => {
    expect(encoderPolyline6([{ lat: 38.5, lon: -120.2 }])).toBe('_izlhA~rlgdF')
    expect(decoderPolyline6('_izlhA~rlgdF')).toEqual([{ lat: 38.5, lon: -120.2 }])
  })

  it('simplifie une ligne droite à ses deux bouts et garde un coude', () => {
    const droite = Array.from({ length: 20 }, (_, i) => ({ lat: 45, lon: 2 + i * 0.1 }))
    expect(simplifier(droite, 0.001)).toEqual([droite[0], droite[19]])
    expect(simplifier([...droite, { lat: 46, lon: 3.9 }], 0.001)).toHaveLength(3)
  })

  it('projette dans le cadre en gardant le nord en haut', () => {
    const xy = projeterSvg(points, { largeur: 200, hauteur: 100, marge: 10 })
    for (const p of xy) { expect(p.x).toBeGreaterThanOrEqual(10); expect(p.x).toBeLessThanOrEqual(190); expect(p.y).toBeGreaterThanOrEqual(10); expect(p.y).toBeLessThanOrEqual(90) }
    expect(xy[2].y).toBeGreaterThan(xy[0].y)
    expect(xy[2].x).toBeLessThan(xy[0].x)
    expect(cheminSvg(xy)).toMatch(/^M[\d.]+ [\d.]+( L[\d.]+ [\d.]+){2}$/)
  })
})
