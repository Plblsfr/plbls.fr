import { describe, expect, it } from 'vitest'
import { calculEssai } from './essais'
import { gpx, lienApple, lienGoogle, liensGoogle, lienWaze, nomFichier, pointsDuJour, troncons, type PointGps } from './gps'

const ligne = (n: number): PointGps[] => Array.from({ length: n }, (_, i) => ({ nom: `P${i}`, lat: 45 + i / 100, lon: 2 + i / 100 }))

describe('export GPS par jour (C11)', () => {
  it('prend départ, étapes dans l’ordre et nuit du jour', () => {
    const p = pointsDuJour(calculEssai.jours[0])
    expect(p[0].nom).toBe(calculEssai.jours[0].depart.nom)
    expect(p.at(-1)).toMatchObject({ lat: calculEssai.jours[0].nuit?.lat, lon: calculEssai.jours[0].nuit?.lon })
  })

  it('ouvre Google Maps en voiture avec les étapes', () => {
    const url = new URL(lienGoogle(ligne(3)))
    expect(url.origin + url.pathname).toBe('https://www.google.com/maps/dir/')
    expect(url.searchParams.get('travelmode')).toBe('driving')
    expect(url.searchParams.get('origin')).toBe('45.000000,2.000000')
    expect(url.searchParams.get('destination')).toBe('45.020000,2.020000')
    expect(url.searchParams.get('waypoints')).toBe('45.010000,2.010000')
  })

  it('découpe au-delà de 9 étapes en tronçons qui se suivent', () => {
    expect(troncons(ligne(11))).toHaveLength(1)
    const t = troncons(ligne(14))
    expect(t).toHaveLength(2)
    expect(t[0]).toHaveLength(11)
    expect(t[1][0]).toEqual(t[0].at(-1))
    expect(t[1].at(-1)?.nom).toBe('P13')
    expect(liensGoogle(ligne(14)).every((u) => (new URL(u).searchParams.get('waypoints') ?? '').split('|').length <= 9)).toBe(true)
  })

  it('ouvre Apple Plans et Waze', () => {
    expect(lienApple(ligne(3))).toBe('https://maps.apple.com/?saddr=45.000000,2.000000&daddr=45.010000,2.010000+to:45.020000,2.020000&dirflg=d')
    expect(lienWaze(ligne(3))).toBe('https://waze.com/ul?ll=45.020000,2.020000&navigate=yes')
  })

  it('écrit un GPX 1.1 valide et échappé', () => {
    const doc = new DOMParser().parseFromString(gpx('Lyon → Biarritz & retour', [{ nom: 'Chez <Léa>', lat: 45.7, lon: 4.8 }, ...ligne(2)]), 'application/xml')
    expect(doc.querySelector('parsererror')).toBeNull()
    expect(doc.documentElement.getAttribute('version')).toBe('1.1')
    expect(doc.querySelector('rte > name')?.textContent).toBe('Lyon → Biarritz & retour')
    const pts = [...doc.querySelectorAll('rtept')]
    expect(pts).toHaveLength(3)
    expect(pts[0].getAttribute('lat')).toBe('45.700000')
    expect(pts[0].querySelector('name')?.textContent).toBe('Chez <Léa>')
    expect(nomFichier('Lyon → Biarritz', 1)).toBe('lyon-biarritz-jour-2.gpx')
  })
})
