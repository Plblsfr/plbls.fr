import type { IconName } from '@plbls/ui-svelte'
import { notify } from '../../../socle/lib/ui'
import type { Media } from '../api'
import { Atelier, charger, deposerRetouche, exporter, lireRetouche } from './atelier'
import { reduire } from './masques'
import { ameliorer, copiable, normaliser, type OutilNote, type Reglages, type Retouche, type Trait } from './modele'

export type Onglet = 'suggestions' | 'recadrer' | 'reglages' | 'courbes' | 'filtres' | 'retouche' | 'annoter' | 'plus'
export interface Passe { label: string; r: Retouche; quand: Date }
export interface Prereglage { nom: string; reglages: Reglages }
export type CleSuggestion = 'ameliorer' | 'ciel' | 'portrait' | 'bruit' | 'nb'

export const SUGGESTIONS: { cle: CleSuggestion | 'gomme'; titre: string; texte: string; icone: IconName }[] = [
  { cle: 'ameliorer', titre: 'Améliorer', texte: 'Lumière et couleurs en un appui', icone: 'etincelle' },
  { cle: 'ciel', titre: 'Ciel', texte: 'Ciel plus profond', icone: 'nuage' },
  { cle: 'portrait', titre: 'Portrait', texte: 'Flou d’arrière-plan, lumière du visage', icone: 'perso' },
  { cle: 'gomme', titre: 'Effacer un détail', texte: 'Un passant, un objet, une tache', icone: 'gomme' },
  { cle: 'bruit', titre: 'Réduire le bruit', texte: 'Photos de nuit', icone: 'goutte' },
  { cle: 'nb', titre: 'Noir et blanc', texte: 'Conversion dynamique', icone: 'filtre' },
]

const CLE = 'pellicule.prereglages'
const egal = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

export function lirePrereglages(): Prereglage[] {
  try {
    const l: unknown = JSON.parse(localStorage.getItem(CLE) ?? '[]')
    return Array.isArray(l) ? l.filter((p) => typeof p?.nom === 'string').map((p) => ({ nom: p.nom, reglages: copiable(p.reglages ?? {}) })) : []
  } catch { return [] }
}

export function contient(r: Retouche, mod: Reglages): boolean {
  const { zones, ...plats } = mod
  return Object.entries(plats).every(([k, v]) => egal(r[k as keyof Retouche], v)) && Object.entries(zones ?? {}).every(([z, v]) => egal(r.zones?.[z as 'sky'], v))
}

export function basculer(r: Retouche, mod: Reglages): Retouche {
  const retire = contient(r, mod)
  const { zones, ...plats } = mod
  const n: Retouche = { ...r, zones: { ...r.zones } }
  for (const [k, v] of Object.entries(plats)) Object.assign(n, { [k]: retire ? undefined : v })
  for (const [z, v] of Object.entries(zones ?? {})) Object.assign(n.zones!, { [z]: retire ? undefined : v })
  return n
}

export class Editeur {
  r = $state.raw<Retouche>({})
  passes = $state.raw<Passe[]>([])
  position = $state(0)
  onglet = $state<Onglet>('reglages')
  pret = $state(false)
  calcul = $state(false)
  occupe = $state<'' | 'enregistrer' | 'exporter'>('')
  avant = $state(false)
  format = $state<number | null>(null)
  outil = $state<Trait['tool']>('erase')
  taille = $state(30)
  douceur = $state(50)
  outilNote = $state<OutilNote | 'erase'>('pen')
  couleur = $state('#e8634a')
  epaisseur = $state(30)
  prereglages = $state.raw<Prereglage[]>(lirePrereglages())
  largeur = $state(1)
  hauteur = $state(1)
  auto: Reglages = {}
  atelier: Atelier | null = null
  vignette = $state('')
  private jeton = 0
  private fini = false

  constructor(readonly media: Media) {}

  readonly peutAnnuler = $derived(this.position > 0)
  readonly peutRetablir = $derived(this.position < this.passes.length - 1)
  readonly modifiee = $derived(this.passes.length > 0 && !egal(normaliser(this.r), normaliser(this.passes[0].r)))
  readonly vierge = $derived(egal(normaliser(this.r), {}))

  async ouvrir() {
    const [r, base] = await Promise.all([lireRetouche(this.media), charger(this.media.id, this.media.preview ? 'preview' : 'thumbnail')])
    if (this.fini) return
    this.atelier = new Atelier(base)
    this.largeur = this.atelier.base.width
    this.hauteur = this.atelier.base.height
    const petite = reduire(base, 256)
    this.auto = normaliser(ameliorer(petite.getImageData(0, 0, petite.canvas.width, petite.canvas.height).data))
    this.vignette = reduire(base, 160).canvas.toDataURL('image/jpeg', 0.8)
    this.r = r
    this.passes = [{ label: 'Ouverture', r, quand: new Date() }]
    this.pret = true
  }

  detruire() {
    this.fini = true
    this.jeton++
    this.atelier?.detruire()
  }

  regler(mod: Partial<Retouche>) { this.r = { ...this.r, ...mod } }

  valider(label: string) {
    const derniere = this.passes[this.position]
    if (!derniere || egal(derniere.r, this.r)) return
    const nom = label.replace(/ [+−-]?[\d,]+[°%]?$/, '')
    const suite = this.position > 0 && nom !== label && derniere.label.startsWith(`${nom} `) && /[\d,]+[°%]?$/.test(derniere.label)
    this.passes = [...this.passes.slice(0, suite ? this.position : this.position + 1), { label, r: this.r, quand: new Date() }]
    this.position = this.passes.length - 1
  }

  faire(label: string, mod: Partial<Retouche>) { this.regler(mod); this.valider(label) }

  aller(i: number) {
    if (!this.passes[i]) return
    this.position = i
    this.r = this.passes[i].r
  }

  suggestion(cle: CleSuggestion): Reglages {
    if (cle === 'ameliorer') return this.auto
    if (cle === 'ciel') return { zones: { sky: { exposure: -20, contrast: 15, saturation: 30 } } }
    if (cle === 'portrait') return { blur: 55, zones: { subject: { exposure: 10 } } }
    if (cle === 'bruit') return { denoise: 45, sharpness: 10 }
    return { filter: 'silver', strength: 100, contrast: 15, clarity: 20 }
  }

  async suggerer(cle: CleSuggestion, titre: string) {
    if ((cle === 'ciel' && !(await this.zone('ciel'))) || (cle === 'portrait' && !(await this.zone('sujet')))) return
    this.faire(titre, basculer(this.r, this.suggestion(cle)))
  }

  async zone(z: 'ciel' | 'sujet'): Promise<boolean> {
    if (!this.atelier) return false
    this.calcul = true
    try {
      await new Promise((f) => setTimeout(f, 30))
      if (await this.atelier.masque(z)) return true
      notify.info(z === 'ciel' ? 'Aucun ciel trouvé sur cette photo.' : 'Aucune personne trouvée sur cette photo.')
    } catch (e) { notify.error(e, 'La détection a échoué.') } finally { this.calcul = false }
    return false
  }

  async peindre(r: Retouche, l: number, h: number, plein: boolean) {
    const a = this.atelier
    if (!a) return
    const jeton = ++this.jeton
    if (!a.pret(r)) {
      this.calcul = true
      try {
        const rates = await a.preparer(r)
        if (rates.length && jeton === this.jeton) {
          notify.info('Zone trop grande pour être effacée : peins une zone plus petite.')
          this.aller(this.position - 1)
        }
      } catch (e) { notify.error(e, 'La retouche n’a pas pu être appliquée.') } finally { if (jeton === this.jeton) this.calcul = false }
    }
    requestAnimationFrame(() => { if (jeton === this.jeton) a.dessiner(r, l, h, plein) })
  }

  memoriser(nom: string) {
    this.prereglages = [...this.prereglages.filter((p) => p.nom !== nom), { nom, reglages: copiable(this.r) }]
    this.ranger()
  }

  oublier(nom: string) {
    this.prereglages = this.prereglages.filter((p) => p.nom !== nom)
    this.ranger()
  }

  private ranger() {
    try { localStorage.setItem(CLE, JSON.stringify(this.prereglages)) } catch { notify.fail('Le préréglage n’a pas pu être gardé sur cet appareil.') }
  }

  appliquer(reglages: Reglages, label: string) {
    const nue: Retouche = { ...this.r }
    for (const c of Object.keys(copiable(nue))) delete nue[c as keyof Retouche]
    this.r = { ...nue, ...reglages }
    this.valider(label)
  }

  async enregistrer(): Promise<Media | null> {
    this.occupe = 'enregistrer'
    try { return await deposerRetouche(this.media, this.r) } catch (e) { notify.error(e, 'La retouche n’a pas été enregistrée.'); return null } finally { this.occupe = '' }
  }

  async exporter() {
    this.occupe = 'exporter'
    try { await exporter(this.media, this.r) } catch (e) { notify.error(e, 'L’export a échoué.') } finally { this.occupe = '' }
  }
}
