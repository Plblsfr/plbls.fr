import { peindre } from './rendu'
import type { Trait } from './modele'

interface Niveau { l: number; h: number; px: Float32Array; trou: Uint8Array }

const R = 3
const COTE = 360

function hasard(graine: number) {
  let s = graine >>> 0
  return () => {
    s = (s + 0x6d2b79f5) >>> 0
    let t = Math.imul(s ^ (s >>> 15), 1 | s)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

function moitie(n: Niveau): Niveau {
  const l = Math.max(1, n.l >> 1), h = Math.max(1, n.h >> 1)
  const px = new Float32Array(l * h * 3), trou = new Uint8Array(l * h)
  for (let y = 0; y < h; y++) for (let x = 0; x < l; x++) {
    let s = 0
    const k = y * l + x, c = [0, 0, 0]
    for (let j = 0; j < 2; j++) for (let i = 0; i < 2; i++) {
      const q = Math.min(n.h - 1, y * 2 + j) * n.l + Math.min(n.l - 1, x * 2 + i)
      if (n.trou[q]) continue
      s++
      for (let e = 0; e < 3; e++) c[e] += n.px[q * 3 + e]
    }
    if (s < 2) trou[k] = 1
    if (s) for (let e = 0; e < 3; e++) px[k * 3 + e] = c[e] / s
  }
  return { l, h, px, trou }
}

function diffuser(n: Niveau) {
  const reste = n.trou.slice()
  for (let tour = 0; tour < n.l + n.h; tour++) {
    const faits: number[] = []
    for (let y = 0; y < n.h; y++) for (let x = 0; x < n.l; x++) {
      const k = y * n.l + x
      if (!reste[k]) continue
      let s = 0
      const c = [0, 0, 0]
      for (const [i, j] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
        const u = x + i, v = y + j
        if (u < 0 || v < 0 || u >= n.l || v >= n.h || reste[v * n.l + u]) continue
        s++
        for (let e = 0; e < 3; e++) c[e] += n.px[(v * n.l + u) * 3 + e]
      }
      if (!s) continue
      for (let e = 0; e < 3; e++) n.px[k * 3 + e] = c[e] / s
      faits.push(k)
    }
    if (!faits.length) return
    for (const k of faits) reste[k] = 0
  }
}

const souffle = () => new Promise<void>((r) => setTimeout(r))

export async function combler(px: Uint8ClampedArray, l: number, h: number, trou: Uint8Array): Promise<boolean> {
  const niveaux: Niveau[] = [{ l, h, px: new Float32Array(l * h * 3), trou }]
  for (let i = 0; i < l * h; i++) for (let e = 0; e < 3; e++) niveaux[0].px[i * 3 + e] = px[i * 4 + e]
  while (Math.min(niveaux[niveaux.length - 1].l, niveaux[niveaux.length - 1].h) > 36) niveaux.push(moitie(niveaux[niveaux.length - 1]))
  const alea = hasard(l * 7919 + h)
  let ancien: { l: number; h: number; nnf: Int32Array } | null = null
  for (let k = niveaux.length - 1; k >= 0; k--) {
    const n = niveaux[k]
    const { l: W, h: H } = n
    const sources: number[] = [], cibles: number[] = []
    const valide = new Uint8Array(W * H)
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      let touche = false
      for (let j = -R; j <= R && !touche; j++) for (let i = -R; i <= R; i++) {
        const u = x + i, v = y + j
        if (u >= 0 && v >= 0 && u < W && v < H && n.trou[v * W + u]) { touche = true; break }
      }
      const q = y * W + x
      if (touche) cibles.push(q)
      else if (x >= R && y >= R && x < W - R && y < H - R) { valide[q] = 1; sources.push(q) }
    }
    if (!cibles.length) continue
    if (sources.length < 20) { if (k === 0) return false; continue }
    const au = () => sources[Math.floor(alea() * sources.length)]
    const nnf = new Int32Array(W * H).fill(-1), dist = new Float32Array(W * H).fill(Infinity)
    const distance = (a: number, b: number, max: number) => {
      const ax = a % W, ay = (a / W) | 0
      let d = 0, vus = 0
      for (let j = -R; j <= R; j++) {
        const v = ay + j
        if (v < 0 || v >= H) continue
        for (let i = -R; i <= R; i++) {
          const u = ax + i
          if (u < 0 || u >= W) continue
          const p = (v * W + u) * 3, q = (b + j * W + i) * 3
          const r = n.px[p] - n.px[q], g = n.px[p + 1] - n.px[q + 1], bl = n.px[p + 2] - n.px[q + 2]
          d += r * r + g * g + bl * bl
          vus++
        }
        if (d > max * 49) return Infinity
      }
      return d / vus
    }
    const voter = () => {
      const somme = new Float32Array(W * H * 3), poids = new Float32Array(W * H)
      const tri = cibles.map((c) => dist[c]).filter(Number.isFinite).sort((a, b) => a - b)
      const sigma = Math.max(20, tri[Math.floor(tri.length * 0.6)] ?? 20)
      for (const c of cibles) {
        const s = nnf[c]
        if (s < 0) continue
        const p = Math.exp(-dist[c] / sigma) + 1e-4, cx = c % W, cy = (c / W) | 0
        for (let j = -R; j <= R; j++) for (let i = -R; i <= R; i++) {
          const u = cx + i, v = cy + j
          if (u < 0 || v < 0 || u >= W || v >= H) continue
          const q = v * W + u
          if (!n.trou[q]) continue
          const z = (s + j * W + i) * 3
          poids[q] += p
          for (let e = 0; e < 3; e++) somme[q * 3 + e] += n.px[z + e] * p
        }
      }
      for (let q = 0; q < W * H; q++) if (n.trou[q] && poids[q]) for (let e = 0; e < 3; e++) n.px[q * 3 + e] = somme[q * 3 + e] / poids[q]
    }
    if (ancien) {
      for (const c of cibles) {
        const x = c % W, y = (c / W) | 0
        const s = ancien.nnf[Math.min(ancien.h - 1, y >> 1) * ancien.l + Math.min(ancien.l - 1, x >> 1)]
        const q = s < 0 ? -1 : (((s / ancien.l) | 0) * 2 + (y & 1)) * W + (s % ancien.l) * 2 + (x & 1)
        nnf[c] = q >= 0 && valide[q] ? q : au()
        dist[c] = 1
      }
      voter()
    } else {
      diffuser(n)
      for (const c of cibles) nnf[c] = au()
    }
    const tours = k === 0 ? 2 : k === niveaux.length - 1 ? 8 : 4
    for (let t = 0; t < tours; t++) {
      for (const c of cibles) dist[c] = distance(c, nnf[c], Infinity)
      for (let passe = 0; passe < 3; passe++) {
        const sens = passe % 2 ? -1 : 1
        for (let i = 0; i < cibles.length; i++) {
          const c = cibles[sens > 0 ? i : cibles.length - 1 - i]
          const essayer = (q: number) => {
            if (q < 0 || q >= W * H || !valide[q] || q === nnf[c]) return
            const d = distance(c, q, dist[c])
            if (d < dist[c]) { dist[c] = d; nnf[c] = q }
          }
          for (const pas of [sens, sens * W]) {
            const v = c - pas
            if (v >= 0 && v < W * H && nnf[v] >= 0) essayer(nnf[v] + pas)
          }
          for (let r = Math.max(W, H); r >= 1; r >>= 1) {
            const x = (nnf[c] % W) + Math.round((alea() * 2 - 1) * r), y = ((nnf[c] / W) | 0) + Math.round((alea() * 2 - 1) * r)
            if (x >= 0 && y >= 0 && x < W && y < H) essayer(y * W + x)
          }
        }
        await souffle()
      }
      voter()
    }
    ancien = { l: W, h: H, nnf }
  }
  for (let i = 0; i < l * h; i++) if (trou[i]) for (let e = 0; e < 3; e++) px[i * 4 + e] = niveaux[0].px[i * 3 + e]
  return true
}

export interface Piece { toile: HTMLCanvasElement; x: number; y: number }

export async function effacer(toile: HTMLCanvasElement, t: Trait): Promise<Piece | null> {
  const { width: w, height: h } = toile
  const rayon = (t.size * Math.max(w, h)) / 2
  const xs = t.points.map((p) => p[0] * w), ys = t.points.map((p) => p[1] * h)
  const [x0, x1, y0, y1] = [Math.min(...xs) - rayon, Math.max(...xs) + rayon, Math.min(...ys) - rayon, Math.max(...ys) + rayon]
  const marge = Math.max(x1 - x0, y1 - y0) * 0.9 + 24
  const gx = Math.max(0, Math.floor(x0 - marge)), gy = Math.max(0, Math.floor(y0 - marge))
  const gl = Math.min(w, Math.ceil(x1 + marge)) - gx, gh = Math.min(h, Math.ceil(y1 + marge)) - gy
  if (gl < 16 || gh < 16) return null
  const k = Math.min(1, COTE / Math.max(gl, gh))
  const l = Math.max(16, Math.round(gl * k)), hh = Math.max(16, Math.round(gh * k))
  const neuve = (a: number, b: number) => Object.assign(document.createElement('canvas'), { width: a, height: b })
  const petit = neuve(l, hh), pc = petit.getContext('2d', { willReadFrequently: true })!
  pc.imageSmoothingQuality = 'high'
  pc.drawImage(toile, gx, gy, gl, gh, 0, 0, l, hh)
  const masque = neuve(gl, gh), mc = masque.getContext('2d')!
  mc.fillRect(0, 0, gl, gh)
  const local: Trait = { ...t, soft: 0, size: ((rayon + 2 / k) * 2) / Math.max(gl, gh), points: t.points.map(([x, y]) => [(x * w - gx) / gl, (y * h - gy) / gh]) }
  peindre(mc, local, gl, gh)
  const mp = neuve(l, hh), mpc = mp.getContext('2d', { willReadFrequently: true })!
  mpc.drawImage(masque, 0, 0, l, hh)
  const lu = mpc.getImageData(0, 0, l, hh).data
  const trou = new Uint8Array(l * hh)
  for (let i = 0; i < trou.length; i++) trou[i] = lu[i * 4] > 60 ? 1 : 0
  const image = pc.getImageData(0, 0, l, hh)
  if (!(await combler(image.data, l, hh, trou))) return null
  pc.putImageData(image, 0, 0)
  const piece = neuve(gl, gh), ctx = piece.getContext('2d')!
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(petit, 0, 0, gl, gh)
  mc.globalCompositeOperation = 'source-over'
  mc.fillRect(0, 0, gl, gh)
  peindre(mc, { ...local, soft: Math.min(60, (400 / k) / Math.max(1, rayon)) }, gl, gh)
  const alpha = mc.getImageData(0, 0, gl, gh)
  for (let i = 0; i < alpha.data.length; i += 4) alpha.data[i + 3] = alpha.data[i]
  mc.putImageData(alpha, 0, 0)
  ctx.globalCompositeOperation = 'destination-in'
  ctx.drawImage(masque, 0, 0)
  return { toile: piece, x: gx, y: gy }
}
