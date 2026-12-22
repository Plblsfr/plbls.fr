import type { IconName } from '@plbls/ui-svelte'

export type Cadre = [number, number, number, number]
export type Point = [number, number]
export type Matrice = [number, number, number, number, number, number, number, number, number]

export type Reglage = 'exposure' | 'brightness' | 'contrast' | 'highlights' | 'shadows' | 'whites' | 'blacks' | 'saturation' | 'vibrance' | 'warmth' | 'tint' | 'skin' | 'sharpness' | 'clarity' | 'denoise' | 'dehaze' | 'vignette' | 'grain' | 'blur'
export type Zone = 'sky' | 'subject' | 'background'
export type ReglageZone = 'exposure' | 'contrast' | 'saturation' | 'warmth'
export type Pinceau = 'light' | 'color' | 'blur' | 'sharp'
export type OutilNote = 'pen' | 'highlight' | 'arrow' | 'text'
export type Canal = 'rgb' | 'r' | 'g' | 'b'

export interface Trait { tool: Pinceau | 'erase'; size: number; soft: number; points: Point[] }
export interface Note { tool: OutilNote; color: string; size: number; points: Point[]; text?: string }

export interface Reglages extends Partial<Record<Reglage, number>> {
  filter?: string
  strength?: number
  curves?: Partial<Record<Canal, Point[]>>
  zones?: Partial<Record<Zone, Partial<Record<ReglageZone, number>>>>
}

export interface Retouche extends Reglages {
  crop?: Cadre
  turn?: number
  flip?: boolean
  straighten?: number
  tiltX?: number
  tiltY?: number
  local?: Partial<Record<Pinceau, number>>
  strokes?: Trait[]
  notes?: Note[]
}

export const CADRE_PLEIN: Cadre = [0, 0, 1, 1]
export const COURBE_DROITE: Point[] = [[0, 0], [1, 1]]

export interface DefReglage { cle: Reglage; label: string; icone: IconName; min: number }

const def = (cle: Reglage, label: string, icone: DefReglage['icone'], min = -100): DefReglage => ({ cle, label, icone, min })

export const GROUPES: { titre: string; reglages: DefReglage[] }[] = [
  { titre: 'Lumière', reglages: [def('exposure', 'Exposition', 'soleil'), def('brightness', 'Luminosité', 'oeil'), def('contrast', 'Contraste', 'contraste'), def('highlights', 'Hautes lumières', 'soleil'), def('shadows', 'Ombres', 'lune'), def('whites', 'Blancs', 'contraste'), def('blacks', 'Noirs', 'contraste')] },
  { titre: 'Couleur', reglages: [def('saturation', 'Saturation', 'goutte'), def('vibrance', 'Vibrance', 'goutte'), def('warmth', 'Chaleur', 'thermometre'), def('tint', 'Teinte', 'goutte'), def('skin', 'Tons chair', 'perso')] },
  { titre: 'Détails', reglages: [def('sharpness', 'Netteté', 'etincelle'), def('clarity', 'Clarté', 'cible'), def('denoise', 'Réduction du bruit', 'grid', 0), def('dehaze', 'Voile', 'nuage')] },
  { titre: 'Effets', reglages: [def('vignette', 'Vignette', 'vignette'), def('grain', 'Grain', 'grid', 0), def('blur', 'Flou d’arrière-plan', 'gens', 0)] },
]
export const REGLAGES = GROUPES.flatMap((g) => g.reglages)
export const ZONES: { cle: Zone; label: string }[] = [{ cle: 'sky', label: 'Ciel' }, { cle: 'subject', label: 'Sujet' }, { cle: 'background', label: 'Arrière-plan' }]
export const REGLAGES_ZONE: { cle: ReglageZone; label: string }[] = [{ cle: 'exposure', label: 'Lumière' }, { cle: 'contrast', label: 'Contraste' }, { cle: 'saturation', label: 'Couleur' }, { cle: 'warmth', label: 'Chaleur' }]
export const PINCEAUX: Pinceau[] = ['light', 'color', 'blur', 'sharp']

type Operation = ['grayscale' | 'sepia' | 'saturate' | 'contrast' | 'brightness', number]
export interface Filtre { cle: string; label: string; ops: Operation[] }
export const FILTRES: Filtre[] = [
  { cle: '', label: 'Original', ops: [] },
  { cle: 'lake', label: 'Lac', ops: [['saturate', 1.35], ['contrast', 1.08]] },
  { cle: 'frost', label: 'Givre', ops: [['saturate', 0.7], ['brightness', 1.08]] },
  { cle: 'honey', label: 'Miel', ops: [['sepia', 0.35], ['saturate', 1.2]] },
  { cle: 'silver', label: 'Argent', ops: [['grayscale', 1], ['contrast', 1.15]] },
  { cle: 'mist', label: 'Brume', ops: [['contrast', 0.85], ['brightness', 1.1]] },
  { cle: 'vivid', label: 'Éclatant', ops: [['saturate', 1.5], ['contrast', 1.1]] },
  { cle: 'warm', label: 'Chaud', ops: [['sepia', 0.25], ['saturate', 1.25]] },
  { cle: 'fade', label: 'Doux', ops: [['contrast', 0.85], ['brightness', 1.08], ['saturate', 0.8]] },
  { cle: 'vintage', label: 'Ancien', ops: [['sepia', 0.35], ['contrast', 1.1], ['saturate', 0.85]] },
  { cle: 'sepia', label: 'Sépia', ops: [['sepia', 0.8]] },
  { cle: 'bw', label: 'Noir et blanc', ops: [['grayscale', 1]] },
]
export const cssFiltre = (f: Filtre) => f.ops.map(([n, v]) => `${n}(${v})`).join(' ')

const IDENTITE: Matrice = [1, 0, 0, 0, 1, 0, 0, 0, 1]
export function produit(a: Matrice, b: Matrice): Matrice {
  const r = [] as number[]
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) r.push(a[i * 3] * b[j] + a[i * 3 + 1] * b[j + 3] + a[i * 3 + 2] * b[j + 6])
  return r as Matrice
}

function melange(gris: number[], v: number): Matrice {
  const m = gris.map((g, i) => g + (IDENTITE[i] - g) * v)
  return m as Matrice
}
const LUMA = [0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722, 0.2126, 0.7152, 0.0722]
const SEPIA = [0.393, 0.769, 0.189, 0.349, 0.686, 0.168, 0.272, 0.534, 0.131]

export function couleurFiltre(cle: string | undefined, force = 100): { m: Matrice; o: number } {
  let m = IDENTITE, o = 0
  for (const [n, v] of FILTRES.find((f) => f.cle === (cle ?? ''))?.ops ?? []) {
    if (n === 'brightness' || n === 'contrast') {
      m = m.map((x) => x * v) as Matrice
      o = o * v + (n === 'contrast' ? (1 - v) / 2 : 0)
    } else m = produit(n === 'sepia' ? melange(SEPIA, 1 - v) : melange(LUMA, n === 'grayscale' ? 1 - v : v), m)
  }
  const t = force / 100
  return { m: m.map((x, i) => IDENTITE[i] + (x - IDENTITE[i]) * t) as Matrice, o: o * t }
}

export function inverse(m: Matrice): Matrice {
  const [a, b, c, d, e, f, g, h, i] = m
  const A = e * i - f * h, B = f * g - d * i, C = d * h - e * g
  const k = 1 / (a * A + b * B + c * C)
  return [A * k, (c * h - b * i) * k, (b * f - c * e) * k, B * k, (a * i - c * g) * k, (c * d - a * f) * k, C * k, (b * g - a * h) * k, (a * e - b * d) * k]
}

export function projeter(m: Matrice, [x, y]: Point): Point {
  const d = m[6] * x + m[7] * y + m[8]
  return [(m[0] * x + m[1] * y + m[2]) / d, (m[3] * x + m[4] * y + m[5]) / d]
}

type Geometrie = Pick<Retouche, 'turn' | 'flip' | 'straighten' | 'tiltX' | 'tiltY'>
export const quartDeTour = (r: Geometrie) => ((((r.turn ?? 0) % 360) + 360) % 360) / 90
export const tailleTournee = (r: Geometrie, w: number, h: number): Point => (quartDeTour(r) % 2 ? [h, w] : [w, h])

export function versSource(r: Geometrie, w: number, h: number): Matrice {
  const [W, H] = tailleTournee(r, w, h)
  const a = (-(r.straighten ?? 0) * Math.PI) / 180
  const cos = Math.cos(a), sin = Math.sin(a)
  const tx = ((r.tiltX ?? 0) / 100) * 0.45, ty = ((r.tiltY ?? 0) / 100) * 0.45
  const centre: Matrice = [W, 0, -W / 2, 0, H, -H / 2, 0, 0, 1]
  const tour: Matrice = [cos, -sin, 0, sin, cos, 0, 0, 0, 1]
  const fuite: Matrice = [1, 0, 0, 0, 1, 0, (tx * 2) / W, (ty * 2) / H, 1]
  const uv: Matrice = [(r.flip ? -1 : 1) / W, 0, 0.5, 0, 1 / H, 0.5, 0, 0, 1]
  const quarts: Matrice[] = [IDENTITE, [0, 1, 0, -1, 0, 1, 0, 0, 1], [-1, 0, 1, 0, -1, 1, 0, 0, 1], [0, -1, 1, 1, 0, 0, 0, 0, 1]]
  const composer = (k: number) => produit(quarts[quartDeTour(r)], produit(uv, produit(fuite, produit(tour, produit([1 / k, 0, 0, 0, 1 / k, 0, 0, 0, 1], centre)))))
  if (!r.straighten && !r.tiltX && !r.tiltY) return composer(1)
  const dedans = (k: number) => {
    const m = composer(k)
    return ([[0, 0], [1, 0], [0, 1], [1, 1]] as Point[]).every((p) => m[6] * p[0] + m[7] * p[1] + m[8] > 0.05 && projeter(m, p).every((v) => v >= -1e-6 && v <= 1 + 1e-6))
  }
  let bas = 1, haut = 8
  for (let i = 0; i < 24; i++) { const k = (bas + haut) / 2; if (dedans(k)) haut = k; else bas = k }
  return composer(haut)
}

export function matriceSortie(r: Retouche, w: number, h: number, plein = false): Matrice {
  const [x, y, l, t] = plein ? CADRE_PLEIN : (r.crop ?? CADRE_PLEIN)
  return produit(versSource(r, w, h), [l, 0, x, 0, t, y, 0, 0, 1])
}

export function tournerCadre([x, y, l, h]: Cadre): Cadre {
  return [Math.max(0, 1 - y - h), x, h, l]
}

export function pivoter(r: Retouche): Retouche {
  return { ...r, turn: ((r.turn ?? 0) + (r.flip ? 270 : 90)) % 360, crop: r.crop && tournerCadre(r.crop), tiltX: -(r.tiltY ?? 0), tiltY: r.tiltX ?? 0 }
}

export function retourner(r: Retouche): Retouche {
  return { ...r, flip: !r.flip, crop: r.crop && [Math.max(0, 1 - r.crop[0] - r.crop[2]), r.crop[1], r.crop[2], r.crop[3]], straighten: -(r.straighten ?? 0), tiltX: -(r.tiltX ?? 0) }
}

export function ajusterFormat(cadre: Cadre, format: number, W: number, H: number): Cadre {
  const cx = cadre[0] + cadre[2] / 2, cy = cadre[1] + cadre[3] / 2
  const rapport = (format * H) / W
  const l = Math.min(1, rapport), h = l / rapport
  const borne = (c: number, t: number) => Math.min(1 - t, Math.max(0, c - t / 2))
  return [borne(cx, l), borne(cy, h), l, h]
}

export function interpoler(points: Point[]): Uint8Array {
  const p = [...points].sort((a, b) => a[0] - b[0])
  const n = p.length
  const pente = p.slice(1).map((q, i) => (q[1] - p[i][1]) / Math.max(1e-4, q[0] - p[i][0]))
  const t = p.map((_, i) => {
    if (i === 0) return pente[0]
    if (i === n - 1) return pente[n - 2]
    return pente[i - 1] * pente[i] <= 0 ? 0 : (2 * pente[i - 1] * pente[i]) / (pente[i - 1] + pente[i])
  })
  const r = new Uint8Array(256)
  let k = 0
  for (let i = 0; i < 256; i++) {
    const x = i / 255
    while (k < n - 2 && x > p[k + 1][0]) k++
    let y: number
    if (x <= p[0][0]) y = p[0][1]
    else if (x >= p[n - 1][0]) y = p[n - 1][1]
    else {
      const d = Math.max(1e-4, p[k + 1][0] - p[k][0]), s = (x - p[k][0]) / d
      y = (2 * s ** 3 - 3 * s ** 2 + 1) * p[k][1] + (s ** 3 - 2 * s ** 2 + s) * d * t[k] + (3 * s ** 2 - 2 * s ** 3) * p[k + 1][1] + (s ** 3 - s ** 2) * d * t[k + 1]
    }
    r[i] = Math.round(Math.min(1, Math.max(0, y)) * 255)
  }
  return r
}

export function tableCourbes(c: Reglages['curves']): Uint8Array {
  const tout = interpoler(c?.rgb ?? COURBE_DROITE)
  const canaux = (['r', 'g', 'b'] as const).map((k) => interpoler(c?.[k] ?? COURBE_DROITE))
  const r = new Uint8Array(1024)
  for (let i = 0; i < 256; i++) { for (let k = 0; k < 3; k++) r[i * 4 + k] = tout[canaux[k][i]]; r[i * 4 + 3] = 255 }
  return r
}

const nombre = (v: unknown, min: number, max: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : 0)
const objet = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {})
const arrondi = (v: number) => Math.round(v * 1e4) / 1e4
const points = (v: unknown): Point[] => (Array.isArray(v) ? v.filter((p): p is Point => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite)).map(([x, y]): Point => [arrondi(x), arrondi(y)]) : [])

function choisir<K extends string>(o: Record<string, unknown>, cles: readonly K[], min = -100): Partial<Record<K, number>> | undefined {
  const r: Partial<Record<K, number>> = {}
  for (const c of cles) { const v = Math.round(nombre(o[c], min, 100)); if (v) r[c] = v }
  return Object.keys(r).length ? r : undefined
}

const droite = (p: Point[]) => p.length === 2 && p[0].join() === '0,0' && p[1].join() === '1,1'

export function normaliser(brut: unknown): Retouche {
  const o = objet(brut)
  const r: Retouche = {}
  for (const d of REGLAGES) { const v = Math.round(nombre(o[d.cle], d.min, 100)); if (v) r[d.cle] = v }
  if (typeof o.filter === 'string' && FILTRES.some((f) => f.cle && f.cle === o.filter)) {
    r.filter = o.filter
    if (typeof o.strength === 'number') r.strength = Math.round(nombre(o.strength, 0, 100))
  }
  const courbes: NonNullable<Retouche['curves']> = {}
  for (const c of ['rgb', 'r', 'g', 'b'] as const) { const p = points(objet(o.curves)[c]).map(([x, y]): Point => [arrondi(nombre(x, 0, 1)), arrondi(nombre(y, 0, 1))]); if (p.length >= 2 && !droite(p)) courbes[c] = p }
  if (Object.keys(courbes).length) r.curves = courbes
  const zones: NonNullable<Retouche['zones']> = {}
  for (const z of ZONES) { const v = choisir(objet(objet(o.zones)[z.cle]), REGLAGES_ZONE.map((x) => x.cle)); if (v) zones[z.cle] = v }
  if (Object.keys(zones).length) r.zones = zones
  const c = Array.isArray(o.crop) && o.crop.length === 4 ? (o.crop.map((v) => nombre(v, 0, 1)) as Cadre) : null
  if (c && c[2] > 0.01 && c[3] > 0.01 && c.some((v, i) => Math.abs(v - CADRE_PLEIN[i]) > 1e-3)) r.crop = c.map((v) => Math.floor(v * 1e4 + 1e-6) / 1e4) as Cadre
  const quart = quartDeTour({ turn: nombre(o.turn, -3600, 3600) })
  if (quart) r.turn = Math.round(quart) * 90
  if (o.flip === true) r.flip = true
  const angle = Math.round(nombre(o.straighten, -45, 45) * 10) / 10
  if (angle) r.straighten = angle
  for (const k of ['tiltX', 'tiltY'] as const) { const v = Math.round(nombre(o[k], -100, 100)); if (v) r[k] = v }
  const traits = (Array.isArray(o.strokes) ? o.strokes : []).map(objet).flatMap((t): Trait[] => {
    const p = points(t.points)
    return p.length && (t.tool === 'erase' || PINCEAUX.includes(t.tool as Pinceau)) ? [{ tool: t.tool as Trait['tool'], size: nombre(t.size, 0.002, 0.5), soft: nombre(t.soft, 0, 100), points: p }] : []
  })
  if (traits.length) r.strokes = traits
  const local = choisir(objet(o.local), PINCEAUX.filter((p) => traits.some((t) => t.tool === p)))
  if (local) r.local = local
  const notes = (Array.isArray(o.notes) ? o.notes : []).map(objet).flatMap((n): Note[] => {
    const p = points(n.points)
    if (!p.length || !['pen', 'highlight', 'arrow', 'text'].includes(n.tool as string)) return []
    return [{ tool: n.tool as OutilNote, color: /^#[0-9a-f]{6}$/i.test(String(n.color)) ? String(n.color) : '#f7f3ee', size: nombre(n.size, 0.001, 0.3), points: p, ...(n.tool === 'text' ? { text: String(n.text ?? '').slice(0, 300) } : {}) }]
  })
  if (notes.length) r.notes = notes
  return r
}

export const neutre = (r: Retouche) => Object.keys(normaliser(r)).length === 0

export function copiable(r: Retouche): Reglages {
  const { crop: _c, turn: _t, flip: _f, straighten: _s, tiltX: _x, tiltY: _y, local: _l, strokes: _k, notes: _n, ...reste } = normaliser(r)
  return reste
}

export function ouvrirRetouche(edits: unknown, rotation: number, rendu: boolean): Retouche {
  let r = normaliser(edits)
  if (!rendu) return normaliser({ ...r, turn: rotation })
  for (let i = 0; i < rotation / 90; i++) r = pivoter(r)
  return normaliser(r)
}

export function histogramme(px: Uint8ClampedArray): Uint32Array {
  const h = new Uint32Array(256)
  for (let i = 0; i < px.length; i += 4) h[Math.round(px[i] * 0.2126 + px[i + 1] * 0.7152 + px[i + 2] * 0.0722)]++
  return h
}

export function ameliorer(px: Uint8ClampedArray): Partial<Record<Reglage, number>> {
  const h = histogramme(px)
  const total = px.length / 4
  const centile = (c: number) => { let s = 0; for (let i = 0; i < 256; i++) { s += h[i]; if (s >= total * c) return i / 255 } return 1 }
  const bas = centile(0.01), milieu = centile(0.5), haut = centile(0.99)
  let rouge = 0, bleu = 0, sat = 0
  for (let i = 0; i < px.length; i += 4) { rouge += px[i]; bleu += px[i + 2]; const m = Math.max(px[i], px[i + 1], px[i + 2]); sat += m ? (m - Math.min(px[i], px[i + 1], px[i + 2])) / m : 0 }
  const b = (v: number, max: number) => Math.round(Math.min(max, Math.max(-max, v)))
  const r: Partial<Record<Reglage, number>> = {
    exposure: b((0.46 - milieu) * 70, 30),
    contrast: b((0.85 - (haut - bas)) * 60, 25),
    whites: b((0.96 - haut) * 80, 30),
    blacks: b(-(bas - 0.03) * 120, 30),
    shadows: b((0.35 - centile(0.25)) * 60, 25),
    highlights: b((0.78 - centile(0.9)) * 60, 25),
    vibrance: b((0.45 - sat / total) * 60, 25),
    warmth: b(((bleu - rouge) / (rouge + bleu + 1)) * 60, 12),
    clarity: 8,
  }
  return r
}
