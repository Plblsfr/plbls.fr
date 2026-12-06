import type { Jour } from './api'

export interface PointGps { nom: string; lat: number; lon: number }

export const MAX_ETAPES_GOOGLE = 9

const coord = (p: PointGps) => `${p.lat.toFixed(6)},${p.lon.toFixed(6)}`

export function pointsDuJour(j: Jour): PointGps[] {
  const arrivee = j.nuit ? { nom: j.nuit.hebergement?.nom || j.arrivee.nom, lat: j.nuit.lat, lon: j.nuit.lon } : j.arrivee
  return [j.depart, ...[...j.passages].sort((a, b) => a.km - b.km), arrivee].map((p) => ({ nom: p.nom, lat: p.lat, lon: p.lon }))
}

export function troncons(points: PointGps[], max = MAX_ETAPES_GOOGLE): PointGps[][] {
  if (points.length < 2) return []
  const sortie: PointGps[][] = []
  let debut = 0
  while (debut < points.length - 1) {
    const fin = Math.min(points.length - 1, debut + max + 1)
    sortie.push(points.slice(debut, fin + 1))
    debut = fin
  }
  return sortie
}

export function lienGoogle(points: PointGps[]): string {
  const p = new URLSearchParams({ api: '1', origin: coord(points[0]), destination: coord(points[points.length - 1]), travelmode: 'driving' })
  const etapes = points.slice(1, -1)
  if (etapes.length) p.set('waypoints', etapes.map(coord).join('|'))
  return `https://www.google.com/maps/dir/?${p.toString()}`
}

export const liensGoogle = (points: PointGps[]) => troncons(points).map(lienGoogle)

export function lienApple(points: PointGps[]): string {
  const [depart, ...suite] = points
  return `https://maps.apple.com/?saddr=${coord(depart)}&daddr=${suite.map(coord).join('+to:')}&dirflg=d`
}

export const lienWaze = (points: PointGps[]) => { const fin = points[points.length - 1]; return `https://waze.com/ul?ll=${coord(fin)}&navigate=yes` }

const xml = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&apos;')

export function gpx(nom: string, points: PointGps[]): string {
  const rtept = points.map((p) => `    <rtept lat="${p.lat.toFixed(6)}" lon="${p.lon.toFixed(6)}"><name>${xml(p.nom)}</name></rtept>`).join('\n')
  return `<?xml version="1.0" encoding="UTF-8"?>\n<gpx version="1.1" creator="Estompe" xmlns="http://www.topografix.com/GPX/1/1">\n  <rte>\n    <name>${xml(nom)}</name>\n${rtept}\n  </rte>\n</gpx>\n`
}

export const nomFichier = (titre: string, jour: number) => `${titre.normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/gi, '-').replace(/^-|-$/g, '').toLowerCase() || 'voyage'}-jour-${jour + 1}.gpx`
