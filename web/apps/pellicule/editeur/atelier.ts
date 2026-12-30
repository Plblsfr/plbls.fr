import { pelliculeApi, type Media, type Variante } from '../api'
import { effacer, type Piece } from './gomme'
import { masqueCiel, masqueSujet, reduire } from './masques'
import { CADRE_PLEIN, PINCEAUX, copiable, matriceSortie, normaliser, ouvrirRetouche, tailleTournee, type Point, type Reglages, type Retouche, type Trait } from './modele'
import { Rendu, annoter, type Masque } from './rendu'

const COTE_ENREGISTRE = 2048
const COTE_MAX = 8192

export async function charger(id: string, v: Variante): Promise<HTMLCanvasElement> {
  const url = URL.createObjectURL(await pelliculeApi.octets(id, v))
  try {
    const img = new Image()
    img.src = url
    await img.decode()
    return reduire(Object.assign(img, { width: img.naturalWidth, height: img.naturalHeight }), COTE_MAX).canvas
  } finally { URL.revokeObjectURL(url) }
}

export function tailleSortie(r: Retouche, w: number, h: number): Point {
  const [W, H] = tailleTournee(r, w, h)
  const [, , l, t] = r.crop ?? CADRE_PLEIN
  return [Math.max(1, l * W), Math.max(1, t * H)]
}

const memes = (a: Trait[], b: Trait[]) => a.length === b.length && a.every((t, i) => t === b[i])
const gommes = (r: Retouche) => (r.strokes ?? []).filter((t) => t.tool === 'erase')

export class Atelier {
  readonly rendu = new Rendu()
  readonly base: HTMLCanvasElement
  private faits: Trait[] = []
  private pieces = new WeakMap<Trait, Piece | null>()
  private traces = new Map<string, Trait[]>()
  private masques = new Map<'ciel' | 'sujet', Promise<Masque | null>>()
  private poses = new Set<string>()
  private suite: Promise<unknown> = Promise.resolve()

  constructor(base: HTMLCanvasElement) {
    this.base = Math.max(base.width, base.height) > this.rendu.max ? reduire(base, this.rendu.max).canvas : base
    this.rendu.image(this.base)
  }

  masque(zone: 'ciel' | 'sujet'): Promise<Masque | null> {
    let m = this.masques.get(zone)
    if (!m) {
      m = zone === 'ciel' ? Promise.resolve(masqueCiel(this.base)) : masqueSujet(this.base)
      m.catch(() => this.masques.delete(zone))
      this.masques.set(zone, m)
    }
    return m
  }

  private besoins(r: Retouche): ('ciel' | 'sujet')[] {
    return [...(r.zones?.sky ? ['ciel' as const] : []), ...(r.blur || r.zones?.subject || r.zones?.background ? ['sujet' as const] : [])]
  }

  pret(r: Retouche) { return memes(this.faits, gommes(r)) && this.besoins(r).every((z) => this.poses.has(z)) }

  preparer(r: Retouche): Promise<Trait[]> {
    const travail = this.suite.then(async () => {
      for (const z of this.besoins(r)) if (!this.poses.has(z)) { this.rendu.masque(z, await this.masque(z)); this.poses.add(z) }
      const voulus = gommes(r)
      if (memes(this.faits, voulus)) return []
      const toile = reduire(this.base, Infinity).canvas
      const ctx = toile.getContext('2d')!
      for (const t of voulus) {
        if (!this.pieces.has(t)) this.pieces.set(t, await effacer(toile, t))
        const p = this.pieces.get(t)
        if (p) ctx.drawImage(p.toile, p.x, p.y)
      }
      this.rendu.image(toile)
      this.faits = voulus
      return voulus.filter((t) => !this.pieces.get(t))
    })
    this.suite = travail.catch(() => {})
    return travail
  }

  dessiner(r: Retouche, l: number, h: number, plein = false) {
    for (const p of PINCEAUX) {
      const traits = (r.strokes ?? []).filter((t) => t.tool === p)
      if (!memes(this.traces.get(p) ?? [], traits)) { this.rendu.pinceau(p, traits); this.traces.set(p, traits) }
    }
    this.rendu.dessiner(r, Math.max(1, Math.round(l)), Math.max(1, Math.round(h)), plein)
  }

  detruire() { this.rendu.detruire() }
}

export async function produire(media: Media, r: Retouche, o: { cote: number; originale: boolean; type: string; qualite: number }): Promise<Blob> {
  const apercu = () => charger(media.id, media.preview ? 'preview' : 'thumbnail')
  const base = o.originale ? await charger(media.id, 'original').catch(apercu) : await apercu()
  const atelier = new Atelier(base)
  try {
    await atelier.preparer(r)
    const { width: w, height: h } = atelier.base
    const [L, H] = tailleSortie(r, w, h)
    const k = Math.min(1, Math.min(o.cote, atelier.rendu.max) / Math.max(L, H))
    atelier.dessiner(r, L * k, H * k)
    const ctx = reduire(atelier.rendu.toile, Infinity)
    annoter(ctx, r.notes ?? [], matriceSortie(r, w, h), w, h)
    return await new Promise((ok, non) => ctx.canvas.toBlob((b) => (b ? ok(b) : non(new Error('L’image retouchée n’a pas pu être créée.'))), o.type, o.qualite))
  } finally { atelier.detruire() }
}

const base64 = (b: Blob) => new Promise<string>((ok, non) => {
  const f = new FileReader()
  f.onload = () => ok(String(f.result).split(',')[1])
  f.onerror = () => non(f.error)
  f.readAsDataURL(b)
})

export async function lireRetouche(media: Media): Promise<Retouche> {
  const edits = media.rendered ? (await pelliculeApi.retouche(media.id)).edits : media.edits
  return ouvrirRetouche(edits, media.rotation, !!media.rendered)
}

export async function deposerRetouche(media: Media, brut: Retouche): Promise<Media> {
  const r = normaliser(brut)
  const { turn = 0, ...reste } = r
  if (!Object.keys(reste).length) return pelliculeApi.modifier(media.id, { edits: null, rotation: turn })
  const originale = !!r.crop && Math.min(r.crop[2], r.crop[3]) < 0.7
  const image = await produire(media, r, { cote: COTE_ENREGISTRE, originale, type: 'image/webp', qualite: 0.92 })
  return pelliculeApi.retoucher(media.id, { edits: r, rotation: 0, image: await base64(image) })
}

export async function collerSur(media: Media, reglages: Reglages): Promise<Media> {
  const r = await lireRetouche(media)
  const neuve = { ...r }
  for (const c of Object.keys(copiable(r))) delete neuve[c as keyof Reglages]
  return deposerRetouche(media, { ...neuve, ...reglages })
}

export async function exporter(media: Media, r: Retouche) {
  const image = await produire(media, r, { cote: COTE_MAX, originale: true, type: 'image/jpeg', qualite: 0.94 })
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(image), download: `${media.name.replace(/\.[^.]+$/, '')} retouchée.jpg` })
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 60_000)
}
