export interface Zone { W: number; H: number; vert: boolean; tir: number }
export interface Groupe { m: string[]; x: number; y: number }
export interface Tenu { noms: string[]; x: number; y: number }
export type Point = { x: number; y: number }
export interface Vol { groupes: Groupe[]; vise: Groupe | null; hors: boolean }

const PAS = 84
const JOINDRE = 112

export function amas(n: number, vert: boolean): Point[] {
  const large = Math.min(vert ? 4 : 9, Math.ceil(Math.sqrt(n)))
  const rangs = n === 7 && !vert ? [2, 3, 2] : Array.from({ length: Math.ceil(n / large) }, (_, i) => Math.min(large, n - i * large))
  return rangs.flatMap((combien, j) => Array.from({ length: combien }, (_, i) => ({ x: (i - (combien - 1) / 2) * 86, y: (j - (rangs.length - 1) / 2) * 80 })))
}

export const rayon = (n: number, vert: boolean) => Math.max(...amas(n, vert).map((p) => Math.hypot(p.x, p.y))) + 52

export function zoneDe(W: number, etapes: string[][], hors: number): Zone {
  const vert = W < 620
  const colonnes = colonnesDe(W, vert)
  const somme = etapes.reduce((t, m) => t + 2 * rayon(m.length, vert), 0)
  return { W, vert, H: Math.max(420, Math.round(vert ? somme * 0.86 : (somme * 300) / W)), tir: Math.max(1, Math.ceil(hors / colonnes)) * PAS + (vert ? 72 : 26) }
}

const colonnesDe = (W: number, vert: boolean) => Math.max(1, Math.floor((W - (vert ? 16 : 236)) / PAS))
export const placeTiroir = (i: number, z: Zone): Point => {
  const colonnes = colonnesDe(z.W, z.vert)
  return { x: (z.vert ? 50 : 264) + (i % colonnes) * PAS, y: z.H + (z.vert ? 94 : 50) + Math.floor(i / colonnes) * PAS }
}

export function ecarter(groupes: Groupe[], z: Zone): Groupe[] {
  const axe = z.vert ? 'y' : 'x'
  const rayons = groupes.map((g) => rayon(g.m.length, z.vert))
  for (let tour = 0; tour < 90; tour++) {
    for (let i = 0; i < groupes.length; i++) {
      for (let j = i + 1; j < groupes.length; j++) {
        const p = groupes[i], q = groupes[j]
        const d = Math.hypot(q.x - p.x, q.y - p.y) || 1
        const manque = rayons[i] + rayons[j] + 10 - d
        if (manque > 0) {
          const ux = (q.x - p.x) / d || 0.1, uy = (q.y - p.y) / d || 0.1
          p.x -= (ux * manque) / 2; p.y -= (uy * manque) / 2
          q.x += (ux * manque) / 2; q.y += (uy * manque) / 2
        }
        if (q[axe] < p[axe] + 12) { const c = (p[axe] + q[axe]) / 2; p[axe] = c - 6; q[axe] = c + 6 }
      }
    }
    groupes.forEach((g, i) => {
      const bord = Math.min(rayons[i], z.W / 2)
      g.x = Math.min(z.W - bord, Math.max(bord, g.x))
      g.y = Math.min(z.H - rayons[i] - 6, Math.max(rayons[i] + 6, g.y))
    })
  }
  return groupes
}

export function ranger(etapes: string[][], z: Zone): Groupe[] {
  const rayons = etapes.map((e) => rayon(e.length, z.vert))
  const total = rayons.reduce((s, r) => s + 2 * r, 0) || 1
  let avance = 0
  return ecarter(etapes.map((m, i) => {
    const long = ((avance + rayons[i]) / total) * (z.vert ? z.H : z.W)
    const travers = (z.vert ? z.W : z.H) / 2 + (i % 2 ? 1 : -1) * (z.vert ? z.W * 0.2 : z.H * 0.16)
    avance += 2 * rayons[i]
    return { m: [...m], x: z.vert ? travers : long, y: z.vert ? long : travers }
  }), z)
}

export function survoler(depart: Groupe[], tenu: Tenu, z: Zone): Vol {
  const axe = z.vert ? 'y' : 'x'
  const groupes = depart.map((g) => ({ x: g.x, y: g.y, m: g.m.filter((n) => !tenu.noms.includes(n)) })).filter((g) => g.m.length)
  if (tenu.y > z.H) return { groupes: ecarter(groupes, z), vise: null, hors: true }
  const seul = tenu.noms.length === 1
  const loin = (g: Groupe, p: Point) => Math.hypot(g.x + p.x - tenu.x, g.y + p.y - tenu.y)
  let vise: Groupe | null = null
  let proche = seul ? JOINDRE : 0
  for (const g of groupes) for (const p of amas(g.m.length, z.vert)) if (loin(g, p) < proche) { proche = loin(g, p); vise = g }
  if (vise) {
    const g = vise
    const places = amas(g.m.length + 1, z.vert)
    const rang = places.reduce((k, p, i) => (loin(g, p) < loin(g, places[k]) ? i : k), places.length - 1)
    g.m = [...g.m.slice(0, rang), ...tenu.noms, ...g.m.slice(rang)]
  } else groupes.push({ m: [...tenu.noms], x: tenu.x, y: tenu.y })
  groupes.sort((p, q) => p[axe] - q[axe])
  return { groupes: ecarter(groupes, z), vise, hors: false }
}

export function deplacer(etapes: string[][], nom: string, ou: number | 'hors', nouvelle = false): string[][] {
  const sans = etapes.map((e) => e.filter((n) => n !== nom))
  if (typeof ou === 'number') {
    if (nouvelle) sans.splice(ou, 0, [nom])
    else if (etapes[ou]?.includes(nom)) return etapes
    else sans[ou].push(nom)
  }
  return sans.filter((e) => e.length)
}

export const reprendre = (ordre: string[][] | null, services: string[]) =>
  (ordre ?? []).map((e) => e.filter((n) => services.includes(n))).filter((e) => e.length)

const f = (n: number) => n.toFixed(1)
export const centre = (points: Point[]): Point => ({ x: points.reduce((t, p) => t + p.x, 0) / points.length, y: points.reduce((t, p) => t + p.y, 0) / points.length })
export const bulle = (points: Point[]) => points.map((p, k) =>
  `M${f(p.x)} ${f(p.y + 6)}h.1${points.slice(k + 1).filter((q) => points.length < 4 || Math.hypot(q.x - p.x, q.y - p.y) < 175).map((q) => `M${f(p.x)} ${f(p.y + 6)}L${f(q.x)} ${f(q.y + 6)}`).join('')}`).join('')
export function fil(a: Point, b: Point, vert: boolean): string {
  const mx = f((a.x + b.x) / 2), my = f((a.y + b.y) / 2)
  return `M${f(a.x)} ${f(a.y)}C${vert ? `${f(a.x)} ${my} ${f(b.x)} ${my}` : `${mx} ${f(a.y)} ${mx} ${f(b.y)}`} ${f(b.x)} ${f(b.y)}`
}
