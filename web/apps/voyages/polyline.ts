import type { Position } from './api'

export function decoderPolyline6(texte: string): Position[] {
  const points: Position[] = []
  let i = 0
  let lat = 0
  let lon = 0
  const lire = () => {
    let resultat = 0
    let decalage = 0
    let octet: number
    do {
      if (i >= texte.length) throw new Error('polyline tronquée')
      octet = texte.charCodeAt(i++) - 63
      resultat |= (octet & 0x1f) << decalage
      decalage += 5
    } while (octet >= 0x20)
    return resultat & 1 ? ~(resultat >> 1) : resultat >> 1
  }
  try {
    while (i < texte.length) {
      lat += lire()
      lon += lire()
      points.push({ lat: lat / 1e6, lon: lon / 1e6 })
    }
  } catch { return points }
  return points
}

export function encoderPolyline6(points: Position[]): string {
  let sortie = ''
  let plat = 0
  let plon = 0
  const ecrire = (v: number) => {
    let n = v < 0 ? ~(v << 1) : v << 1
    while (n >= 0x20) { sortie += String.fromCharCode((0x20 | (n & 0x1f)) + 63); n >>>= 5 }
    sortie += String.fromCharCode(n + 63)
  }
  for (const p of points) {
    const lat = Math.round(p.lat * 1e6)
    const lon = Math.round(p.lon * 1e6)
    ecrire(lat - plat)
    ecrire(lon - plon)
    plat = lat
    plon = lon
  }
  return sortie
}

const ecart = (p: Position, a: Position, b: Position) => {
  const dx = b.lon - a.lon
  const dy = b.lat - a.lat
  const l = dx * dx + dy * dy
  const t = l ? Math.max(0, Math.min(1, ((p.lon - a.lon) * dx + (p.lat - a.lat) * dy) / l)) : 0
  return Math.hypot(p.lon - (a.lon + t * dx), p.lat - (a.lat + t * dy))
}

export function simplifier(points: Position[], tolerance: number): Position[] {
  if (points.length < 3) return points.slice()
  const garde = new Uint8Array(points.length)
  garde[0] = garde[points.length - 1] = 1
  const pile: [number, number][] = [[0, points.length - 1]]
  while (pile.length) {
    const [a, b] = pile.pop()!
    let max = 0
    let indice = -1
    for (let k = a + 1; k < b; k++) {
      const d = ecart(points[k], points[a], points[b])
      if (d > max) { max = d; indice = k }
    }
    if (indice > 0 && max > tolerance) { garde[indice] = 1; pile.push([a, indice], [indice, b]) }
  }
  return points.filter((_, k) => garde[k])
}

export interface Cadre { largeur: number; hauteur: number; marge: number }

export function projeterSvg(points: Position[], cadre: Cadre): { x: number; y: number }[] {
  if (!points.length) return []
  const kx = Math.cos((points.reduce((s, p) => s + p.lat, 0) / points.length) * Math.PI / 180)
  const xs = points.map((p) => p.lon * kx)
  const ys = points.map((p) => -p.lat)
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const echelle = Math.min((cadre.largeur - 2 * cadre.marge) / (x1 - x0 || 1e-9), (cadre.hauteur - 2 * cadre.marge) / (y1 - y0 || 1e-9))
  const ox = (cadre.largeur - (x1 - x0) * echelle) / 2
  const oy = (cadre.hauteur - (y1 - y0) * echelle) / 2
  return xs.map((x, k) => ({ x: Math.round((ox + (x - x0) * echelle) * 10) / 10, y: Math.round((oy + (ys[k] - y0) * echelle) * 10) / 10 }))
}

export function cheminSvg(points: { x: number; y: number }[]): string {
  return points.map((p, k) => `${k ? 'L' : 'M'}${p.x} ${p.y}`).join(' ')
}
