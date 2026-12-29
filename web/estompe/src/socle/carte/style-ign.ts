import type { LayerSpecification, SourceSpecification, StyleSpecification } from 'maplibre-gl'
import { config } from '../../lib/config'

export type Variante = 'clair' | 'sombre'
export type Fond = 'plan' | 'topo' | 'photo'

export const GEOPF = `${config.geopfUrl}/`
export const STYLE_URL = `${import.meta.env.BASE_URL ?? '/'}voyages/plan-ign.json`
export const adresser = (style: string): StyleSpecification => JSON.parse(style.replaceAll('geopf://', GEOPF))
export const lireStyle = async (): Promise<StyleSpecification> => {
  const r = await fetch(STYLE_URL, { signal: AbortSignal.timeout(15_000) })
  if (!r.ok) throw new Error(`style ${r.status}`)
  return adresser(await r.text())
}
export const ATTRIBUTION = '© IGN – Plan IGN · itinéraire Valhalla, données © contributeurs OpenStreetMap'

export const FONDS: { id: Fond; label: string }[] = [{ id: 'plan', label: 'Plan IGN' }, { id: 'topo', label: 'Topo' }, { id: 'photo', label: 'Photo' }]

export const COULEURS = {
  fond: '#f6f1ea',
  autoroute: '#e07a45',
  autorouteBord: '#a8432a',
  nationale: '#f4c35e',
  nationaleBord: '#b9802a',
  numeroAutoroute: '#ffffff',
  numeroNationale: '#3d2a10',
}

const wmts = (couche: string, style: string, format: string) =>
  `${GEOPF}wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=${couche}&STYLE=${style}&TILEMATRIXSET=PM&FORMAT=${format}&TILEMATRIX={z}&TILEROW={y}&TILECOL={x}`

export const SOURCES_RASTER: Record<'ombrage' | 'ortho', SourceSpecification> = {
  ombrage: { type: 'raster', tiles: [wmts('ELEVATION.ELEVATIONGRIDCOVERAGE.SHADOW', 'estompage_grayscale', 'image/png')], tileSize: 256, maxzoom: 15, attribution: '© IGN' },
  ortho: { type: 'raster', tiles: [wmts('ORTHOIMAGERY.ORTHOPHOTOS', 'normal', 'image/jpeg')], tileSize: 256, maxzoom: 19, attribution: '© IGN – photographies aériennes' },
}

export function varianteDeTheme(theme: string | null | undefined, sombreSysteme: boolean): Variante {
  if (theme === 'dark' || theme === 'nuit' || theme === 'oled') return 'sombre'
  if (theme === 'light' || theme === 'sepia') return 'clair'
  return sombreSysteme ? 'sombre' : 'clair'
}

type Valeur = unknown
type Couche = { id: string; type: string; minzoom?: number; paint?: Record<string, Valeur>; layout?: Record<string, Valeur> }

const nomDe = (c: Couche) => c.id.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '')
const estLigne = (c: Couche) => c.type === 'line'
const zoom = (...arrets: (number | string)[]) => ['interpolate', ['linear'], ['zoom'], ...arrets]

function multiplierLargeur(v: Valeur, k: number): Valeur {
  if (typeof v === 'number') return Math.round(v * k * 100) / 100
  if (Array.isArray(v) && v[0] === 'interpolate') return [...v.slice(0, 3), ...v.slice(3).map((x, i) => (i % 2 ? multiplierLargeur(x, k) : x))]
  return v
}

const routeDe = (nom: string) => {
  if (nom.includes('en construction') || nom.includes('souterrain')) return ''
  if (nom.includes('autoroute') && !nom.includes('bretelle')) return 'autoroute'
  if (nom.includes('route principale')) return 'nationale'
  if (nom.includes('route locale') || nom.includes('non classee') || nom.includes('non revetu') || nom.startsWith('chemin')) return 'secondaire'
  return ''
}

const TOPONYMES_GARDES = ['numero de route', 'importance 1', 'importance 2', 'importance 3', 'typoa1 ', 'typoa2 ', 'typoa3 ', 'typoa4 ', 'pays', 'continent', 'ocean']

export function routier(style: StyleSpecification): StyleSpecification {
  const s = structuredClone(style)
  for (const c of s.layers as unknown as Couche[]) {
    const nom = nomDe(c)
    c.paint ??= {}
    c.layout ??= {}
    if (c.id === 'bckgrd') { c.paint['fill-color'] = COULEURS.fond; continue }
    const route = estLigne(c) ? routeDe(nom) : ''
    if (route === 'autoroute') {
      const bord = nom.includes('exterieur')
      if (nom.includes('axe central')) { c.paint['line-opacity'] = 0.6; continue }
      c.paint['line-color'] = bord ? COULEURS.autorouteBord : COULEURS.autoroute
      c.paint['line-width'] = multiplierLargeur(c.paint['line-width'], 1.45)
      if (bord) c.minzoom = 5
      continue
    }
    if (route === 'nationale') {
      const bord = nom.includes('exterieur')
      c.paint['line-color'] = bord ? COULEURS.nationaleBord : COULEURS.nationale
      c.paint['line-width'] = multiplierLargeur(c.paint['line-width'], 1.25)
      if (bord) c.minzoom = 6
      continue
    }
    if (route === 'secondaire') { c.paint['line-opacity'] = zoom(9, 0.4, 12, 0.75, 14, 1); continue }
    if (nom.startsWith('toponyme numero de route - autoroute')) {
      Object.assign(c.layout, { 'text-size': 14, 'symbol-spacing': 280 })
      Object.assign(c.paint, { 'text-color': COULEURS.numeroAutoroute, 'text-halo-color': COULEURS.autorouteBord, 'text-halo-width': 4 })
      c.minzoom = 6
      continue
    }
    if (nom.startsWith('toponyme numero de route - nationale')) {
      Object.assign(c.layout, { 'text-size': 13, 'symbol-spacing': 320 })
      Object.assign(c.paint, { 'text-color': COULEURS.numeroNationale, 'text-halo-color': COULEURS.nationale, 'text-halo-width': 3 })
      c.minzoom = 8
      continue
    }
    if (c.type === 'symbol' && nom.startsWith('toponyme') && !TOPONYMES_GARDES.some((g) => nom.includes(g))) { c.paint['text-opacity'] = zoom(10, 0.5, 14, 0.8, 16, 1); continue }
    if (c.type === 'fill' && nom.startsWith('bati')) { c.paint['fill-opacity'] = zoom(13, 0.35, 16, 0.85); continue }
    if (c.type === 'fill' && nom.startsWith('ocs - vegetation')) { c.paint['fill-opacity'] = zoom(8, 0.55, 13, 0.55, 15, 0.9); continue }
    if (estLigne(c) && nom.startsWith('oro - courbe')) c.paint['line-opacity'] = 0.4
  }
  return s
}

interface Rvba { r: number; v: number; b: number; a: number }

export function lireCouleur(texte: string): Rvba | null {
  const t = texte.trim().toLowerCase()
  let m = /^#([0-9a-f]{3,8})$/.exec(t)
  if (m) {
    const h = m[1]
    if (h.length === 3 || h.length === 4) return { r: parseInt(h[0] + h[0], 16), v: parseInt(h[1] + h[1], 16), b: parseInt(h[2] + h[2], 16), a: h.length === 4 ? parseInt(h[3] + h[3], 16) / 255 : 1 }
    if (h.length === 6 || h.length === 8) return { r: parseInt(h.slice(0, 2), 16), v: parseInt(h.slice(2, 4), 16), b: parseInt(h.slice(4, 6), 16), a: h.length === 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1 }
    return null
  }
  m = /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)\s*(?:,\s*([\d.]+)\s*)?\)$/.exec(t)
  if (m) return { r: Number(m[1]), v: Number(m[2]), b: Number(m[3]), a: m[4] === undefined ? 1 : Number(m[4]) }
  m = /^hsla?\(\s*([\d.]+)\s*,\s*([\d.]+)%\s*,\s*([\d.]+)%\s*(?:,\s*([\d.]+)\s*)?\)$/.exec(t)
  if (m) return { ...depuisTsl(Number(m[1]), Number(m[2]) / 100, Number(m[3]) / 100), a: m[4] === undefined ? 1 : Number(m[4]) }
  return null
}

function enTsl({ r, v, b }: Rvba): [number, number, number] {
  const [x, y, z] = [r / 255, v / 255, b / 255]
  const max = Math.max(x, y, z)
  const min = Math.min(x, y, z)
  const l = (max + min) / 2
  if (max === min) return [0, 0, l]
  const d = max - min
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
  const t = max === x ? (y - z) / d + (y < z ? 6 : 0) : max === y ? (z - x) / d + 2 : (x - y) / d + 4
  return [t * 60, s, l]
}

function depuisTsl(t: number, s: number, l: number): { r: number; v: number; b: number } {
  const c = (1 - Math.abs(2 * l - 1)) * s
  const x = c * (1 - Math.abs(((t / 60) % 2) - 1))
  const m = l - c / 2
  const [a, b, d] = t < 60 ? [c, x, 0] : t < 120 ? [x, c, 0] : t < 180 ? [0, c, x] : t < 240 ? [0, x, c] : t < 300 ? [x, 0, c] : [c, 0, x]
  return { r: Math.round((a + m) * 255), v: Math.round((b + m) * 255), b: Math.round((d + m) * 255) }
}

const ecrire = ({ r, v, b }: { r: number; v: number; b: number }, a: number) => (a >= 1 ? `#${[r, v, b].map((n) => n.toString(16).padStart(2, '0')).join('')}` : `rgba(${r}, ${v}, ${b}, ${Math.round(a * 1000) / 1000})`)

export type Role = 'surface' | 'ligne' | 'texte' | 'halo'

export function assombrirCouleur(texte: string, role: Role): string {
  const c = lireCouleur(texte)
  if (!c) return texte
  const [t, s, l] = enTsl(c)
  if (role === 'texte') return l < 0.5 ? ecrire(depuisTsl(t, s * 0.6, 0.92 - l * 0.3), c.a) : texte
  if (role === 'halo') return l > 0.5 ? ecrire(depuisTsl(t, s * 0.5, 0.08 + (1 - l) * 0.3), c.a) : texte
  if (role === 'ligne' && s > 0.35) return ecrire(depuisTsl(t, s * 0.85, Math.min(l, 0.62) * 0.85), c.a)
  if (role === 'ligne') return ecrire(depuisTsl(t, s * 0.4, 0.2 + (1 - l) * 0.45), c.a)
  return ecrire(depuisTsl(t, s * 0.45, 0.085 + (1 - l) * 0.38), c.a)
}

function transformer(v: Valeur, f: (c: string) => string): Valeur {
  if (typeof v === 'string') return lireCouleur(v) ? f(v) : v
  if (Array.isArray(v)) return v.map((x, i) => (i === 0 && typeof x === 'string' ? x : transformer(x, f)))
  return v
}

const roleDe = (couche: Couche, propriete: string): Role | null => {
  if (!propriete.endsWith('color')) return null
  if (propriete === 'text-halo-color' || propriete === 'icon-halo-color') return 'halo'
  if (propriete === 'text-color' || propriete === 'icon-color') return 'texte'
  return couche.type === 'line' ? 'ligne' : 'surface'
}

export function assombrir(style: StyleSpecification): StyleSpecification {
  const s = structuredClone(style)
  for (const c of s.layers as unknown as Couche[]) {
    if (c.type === 'raster' || !c.paint) continue
    for (const [p, v] of Object.entries(c.paint)) {
      const role = roleDe(c, p)
      if (role) c.paint[p] = transformer(v, (x) => assombrirCouleur(x, role))
    }
  }
  return s
}

const indiceApres = (couches: LayerSpecification[], id: string) => couches.findIndex((c) => c.id === id) + 1

export function styleIgn(base: StyleSpecification, variante: Variante, fond: Fond = 'plan'): StyleSpecification {
  let s = routier(base)
  if (variante === 'sombre' && fond !== 'photo') s = assombrir(s)
  if (fond === 'topo') {
    s.sources = { ...s.sources, ign_ombrage: SOURCES_RASTER.ombrage }
    const premiereLigne = s.layers.findIndex((c) => c.type === 'line')
    s.layers.splice(premiereLigne < 0 ? s.layers.length : premiereLigne, 0, { id: 'voy-ombrage', type: 'raster', source: 'ign_ombrage', paint: { 'raster-opacity': variante === 'sombre' ? 0.3 : 0.4 } })
  }
  if (fond === 'photo') {
    s.sources = { ...s.sources, ign_ortho: SOURCES_RASTER.ortho }
    for (const c of s.layers as unknown as Couche[]) if (c.type === 'fill' || (c.type === 'line' && routeDe(nomDe(c)) === 'secondaire')) c.layout = { ...c.layout, visibility: 'none' }
    s.layers.splice(indiceApres(s.layers, 'bckgrd'), 0, { id: 'voy-ortho', type: 'raster', source: 'ign_ortho' })
  }
  return s
}

export function urlsDuStyle(s: StyleSpecification): string[] {
  const urls: string[] = []
  if (typeof s.sprite === 'string') urls.push(s.sprite)
  else if (Array.isArray(s.sprite)) urls.push(...s.sprite.map((x) => x.url))
  if (s.glyphs) urls.push(s.glyphs)
  for (const src of Object.values(s.sources)) {
    const x = src as { url?: string; tiles?: string[] }
    if (x.url) urls.push(x.url)
    if (x.tiles) urls.push(...x.tiles)
  }
  return urls
}
