export interface Position { lat: number; lon: number }

const R = 6371008.8

export interface Polygone { type: 'Polygon'; coordinates: number[][][] }
export interface Ligne { type: 'LineString'; coordinates: number[][] }
export interface Entite<G extends Polygone | Ligne = Polygone | Ligne> { type: 'Feature'; properties: Record<string, unknown>; geometry: G }
export interface Collection { type: 'FeatureCollection'; features: Entite[] }

export const enFrance = (p: Position) => p.lat >= 41 && p.lat <= 51.5 && p.lon >= -5.8 && p.lon <= 9.9

export function distanceM(a: Position, b: Position): number {
  const ra = (d: number) => d * Math.PI / 180
  const h = Math.sin(ra(b.lat - a.lat) / 2) ** 2 + Math.cos(ra(a.lat)) * Math.cos(ra(b.lat)) * Math.sin(ra(b.lon - a.lon) / 2) ** 2
  return 2 * R * Math.asin(Math.min(1, Math.sqrt(h)))
}

export function cercle(centre: Position, rayonKm: number, cotes = 64): Entite<Polygone> {
  const d = (rayonKm * 1000) / R
  const lat = centre.lat * Math.PI / 180
  const lon = centre.lon * Math.PI / 180
  const anneau: [number, number][] = []
  for (let k = 0; k <= cotes; k++) {
    const az = (2 * Math.PI * (k % cotes)) / cotes
    const la = Math.asin(Math.sin(lat) * Math.cos(d) + Math.cos(lat) * Math.sin(d) * Math.cos(az))
    const lo = lon + Math.atan2(Math.sin(az) * Math.sin(d) * Math.cos(lat), Math.cos(d) - Math.sin(lat) * Math.sin(la))
    anneau.push([Math.round(lo * 180 / Math.PI * 1e6) / 1e6, Math.round(la * 180 / Math.PI * 1e6) / 1e6])
  }
  return { type: 'Feature', properties: {}, geometry: { type: 'Polygon', coordinates: [anneau] } }
}

export type Bornes = [[number, number], [number, number]]

export function bornes(points: Position[]): Bornes | null {
  if (!points.length) return null
  let [o, s, e, n] = [Infinity, Infinity, -Infinity, -Infinity]
  for (const p of points) { o = Math.min(o, p.lon); e = Math.max(e, p.lon); s = Math.min(s, p.lat); n = Math.max(n, p.lat) }
  return [[o, s], [e, n]]
}

export type Boite = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>
const MARGE = 36

export function placeLibre(carte: Boite, { panneau, ruban, outils, zoom }: Partial<Record<'panneau' | 'ruban' | 'outils' | 'zoom', Boite>>) {
  const [l, h] = [carte.right - carte.left, carte.bottom - carte.top]
  const existe = (b?: Boite): b is Boite => !!b && b.right > b.left && b.bottom > b.top
  const feuille = existe(panneau) && panneau.right - panneau.left > l * 0.6
  const m = {
    top: MARGE + (existe(outils) ? outils.bottom - carte.top : 0),
    right: MARGE + (existe(zoom) ? carte.right - zoom.left : 0),
    bottom: MARGE + Math.max(feuille ? carte.bottom - panneau!.top : 0, existe(ruban) ? carte.bottom - ruban.top : 0),
    left: MARGE + (existe(panneau) && !feuille ? panneau.right - carte.left : 0),
  }
  const serrer = (place: number, somme: number) => Math.min(1, Math.max(0, place - MARGE) / somme)
  const [x, y] = [serrer(l, m.left + m.right), serrer(h, m.top + m.bottom)]
  return { top: m.top * y, right: m.right * x, bottom: m.bottom * y, left: m.left * x }
}

export const FRANCE: Bornes = [[-5.2, 41.3], [9.6, 51.1]]

export const ligne = (points: Position[], proprietes: Record<string, unknown> = {}): Entite<Ligne> =>
  ({ type: 'Feature', properties: proprietes, geometry: { type: 'LineString', coordinates: points.map((p) => [p.lon, p.lat]) } })
