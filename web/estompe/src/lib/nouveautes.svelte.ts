import { api } from './api'
import type { ChangelogEntry, ChangelogInput } from './types'

export const RUBRIQUES = [
  { cle: 'new', titre: 'Nouveautés' },
  { cle: 'improvements', titre: 'Améliorations' },
  { cle: 'fixes', titre: 'Corrections' },
] as const satisfies readonly { cle: keyof Pick<ChangelogInput, 'new' | 'improvements' | 'fixes'>; titre: string }[]

export const titreNote = (n: Pick<ChangelogEntry, 'version' | 'title'>): string =>
  n.title || (n.version ? `Estompe ${n.version}` : 'Mise à jour')

export const dateNote = (iso: string): string =>
  new Date(iso).toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' })

export const decouperLigne = (ligne: string, max = 24): { sujet: string; texte: string } => {
  const m = new RegExp(`^([^:]{1,${max}}?)\\s+:\\s+(.+)$`, 's').exec(ligne)
  return m ? { sujet: m[1].trim(), texte: m[2] } : { sujet: '', texte: ligne }
}

export const majuscule = (s: string): string => s.charAt(0).toUpperCase() + s.slice(1)

export type Rubrique = (typeof RUBRIQUES)[number]['cle']
export const ETIQUETTES: Record<Rubrique, string> = { new: 'Nouveau', improvements: 'Mieux', fixes: 'Corrigé' }
export type Groupe = { sujet: string; lignes: { rubrique: Rubrique; texte: string }[] }

export const parSujet = (n: Pick<ChangelogInput, 'new' | 'improvements' | 'fixes'>): Groupe[] => {
  const groupes = new Map<string, Groupe>()
  for (const { cle } of RUBRIQUES) {
    for (const l of n[cle]) {
      const d = decouperLigne(l)
      const sujet = d.sujet || 'Général'
      const g = groupes.get(sujet.toLowerCase()) ?? { sujet, lignes: [] }
      g.lignes.push({ rubrique: cle, texte: majuscule(d.texte) })
      groupes.set(sujet.toLowerCase(), g)
    }
  }
  const l = [...groupes.values()]
  const general = l.findIndex((g) => g.sujet === 'Général')
  if (general > 0) l.unshift(...l.splice(general, 1))
  return l
}

export const resumeNote = (n: Pick<ChangelogInput, 'version' | 'title' | 'intro' | 'highlights' | 'new' | 'improvements' | 'fixes'>): string => {
  if (n.title && n.version) return n.title
  const titres = n.highlights.map((l) => decouperLigne(l, 80).sujet || l)
  const autres = [...n.new, ...n.improvements, ...n.fixes].map((l) => majuscule(decouperLigne(l).texte))
  return n.intro || [...titres, ...autres].slice(0, 2).join(' · ')
}

export const lignes = (texte: string): string[] => texte.split('\n').map((l) => l.trim()).filter(Boolean)

type Contenu = Omit<ChangelogInput, 'published'>
export type LigneEdition = { id: number; rubrique: Rubrique; sujet: string; texte: string }
export type UneEdition = { id: number; titre: string; texte: string }
export type Brouillon = { version: string; title: string; intro: string; warning: string; une: UneEdition[]; lignes: LigneEdition[] }

let compteur = 0
export const nouvelId = (): number => ++compteur
export const ligneVide = (rubrique: Rubrique = 'new', sujet = ''): LigneEdition => ({ id: nouvelId(), rubrique, sujet, texte: '' })
export const UNE_MAX = 3
export const LIGNE_CONSEILLEE = 140

export const versBrouillon = (n: Partial<Contenu>): Brouillon => {
  const lignes = RUBRIQUES.flatMap(({ cle }) => (n[cle] ?? []).map((l) => ({ id: nouvelId(), rubrique: cle, ...decouperLigne(l) })))
  return {
    version: n.version ?? '', title: n.title ?? '', intro: n.intro ?? '', warning: n.warning ?? '',
    une: (n.highlights ?? []).map((l) => { const d = decouperLigne(l, 80); return { id: nouvelId(), titre: d.sujet || l, texte: d.sujet ? d.texte : '' } }),
    lignes: lignes.length ? lignes : [ligneVide()],
  }
}

export const depuisBrouillon = (b: Brouillon): Contenu => {
  const ligne = (l: LigneEdition) => { const sujet = l.sujet.trim(); const texte = l.texte.trim(); return sujet && sujet.toLowerCase() !== 'général' ? `${sujet} : ${texte}` : texte }
  const rubrique = (cle: Rubrique) => b.lignes.filter((l) => l.rubrique === cle && l.texte.trim()).map(ligne)
  return {
    version: b.version.trim(), title: b.title.trim(), intro: b.intro.trim(), warning: b.warning.trim(),
    highlights: b.une.filter((u) => u.titre.trim()).map((u) => (u.texte.trim() ? `${u.titre.trim()} : ${u.texte.trim()}` : u.titre.trim())),
    new: rubrique('new'), improvements: rubrique('improvements'), fixes: rubrique('fixes'),
  }
}

const JARGON = ['bug', 'bugs', 'crash', 'fix', 'refacto', 'api', 'backend', 'frontend', 'endpoint', 'cache', 'null', 'undefined', 'migration', 'regex', 'commit', 'merge', 'websocket', 'token', 'leaflet', 'svelte', 'tauri', 'rust', 'sql', 'json', 'http', 'ticket']

export const alertesLigne = (texte: string): string[] => {
  const mots = new Set(texte.toLowerCase().match(/[a-z0-9à-ÿ]+/g) ?? [])
  const jargon = JARGON.filter((j) => mots.has(j))
  return [
    ...(jargon.length ? [`Jargon : ${jargon.map((j) => `« ${j} »`).join(', ')}`] : []),
    ...(texte.trim().length > LIGNE_CONSEILLEE ? [`Trop long : ${texte.trim().length} caractères (${LIGNE_CONSEILLEE} conseillés)`] : []),
  ]
}

const chaines = (v: unknown, nom: string): string[] => {
  if (v === undefined || v === null) return []
  if (!Array.isArray(v) || v.some((x) => typeof x !== 'string')) throw new Error(`« ${nom} » doit être une liste de textes`)
  return v
}
const chaine = (v: unknown, nom: string): string => {
  if (v === undefined || v === null) return ''
  if (typeof v !== 'string') throw new Error(`« ${nom} » doit être un texte`)
  return v
}

const SECTIONS: [RegExp, 'une' | 'warning' | Rubrique][] = [
  [/une/, 'une'], [/attention|avertissement/, 'warning'], [/nouveaut/, 'new'], [/am[ée]lioration|mieux/, 'improvements'], [/correct|corrig/, 'fixes'],
]

export const importerNote = (texte: string): Brouillon => {
  const t = texte.trim()
  if (!t) throw new Error('Rien à importer')
  if (t.startsWith('{')) {
    let o: Record<string, unknown>
    try { o = JSON.parse(t) } catch { throw new Error('JSON illisible') }
    return versBrouillon({
      version: chaine(o.version, 'version'), title: chaine(o.title, 'title'), intro: chaine(o.intro, 'intro'), warning: chaine(o.warning, 'warning'),
      highlights: chaines(o.highlights, 'highlights'), new: chaines(o.new, 'new'), improvements: chaines(o.improvements, 'improvements'), fixes: chaines(o.fixes, 'fixes'),
    })
  }
  const n: Contenu = { version: '', title: '', intro: '', warning: '', highlights: [], new: [], improvements: [], fixes: [] }
  const intro: string[] = []
  let section: 'intro' | 'une' | 'warning' | Rubrique = 'intro'
  for (const brute of t.split('\n')) {
    const l = brute.trim()
    if (!l) continue
    const titre = /^#\s+(.+)$/.exec(l)
    const rubrique = /^#{2,}\s+(.+)$/.exec(l)
    const avertissement = /^(?:!|(?:attention|avertissement)\s*:)\s*(.+)$/i.exec(l)
    if (titre) {
      n.version = /\d+\.\d+\.\d+/.exec(titre[1])?.[0] ?? ''
      n.title = titre[1].replace(/estompe/i, '').replace(n.version, '').replace(/^[\s—–:·-]+|[\s—–:·-]+$/g, '')
    } else if (rubrique) {
      const nom = rubrique[1].toLowerCase()
      const s = SECTIONS.find(([r]) => r.test(nom))
      if (!s) throw new Error(`Rubrique inconnue : « ${rubrique[1]} »`)
      section = s[1]
    } else if (avertissement && section !== 'warning') {
      n.warning = avertissement[1]
    } else {
      const element = l.replace(/^(?:-\s*\[[ x]\]|[-*•]|\d+[.)])\s+/i, '')
      if (section === 'intro') intro.push(element)
      else if (section === 'warning') n.warning = [n.warning, element].filter(Boolean).join(' ')
      else if (section === 'une') n.highlights.push(element)
      else n[section].push(element)
    }
  }
  n.intro = intro.join(' ')
  if (!n.version && !n.title && !n.intro && !n.highlights.length && RUBRIQUES.every(({ cle }) => !n[cle].length)) throw new Error('Aucune note reconnue dans ce texte')
  return versBrouillon(n)
}

class Nouveautes {
  entries = $state.raw<ChangelogEntry[]>([])
  unread = $state(0)
  chargees = $state(false)
  ecartee = $state(false)
  private surlignees = $state(0)

  get derniere(): ChangelogEntry | undefined {
    return this.unread ? this.entries[0] : undefined
  }

  async load() {
    try {
      const c = await api.changelog()
      this.entries = c.entries
      this.unread = c.unread
      this.chargees = true
    } catch { /* la liste reste celle d'avant */ }
  }

  estNouvelle(index: number): boolean {
    return index < Math.max(this.unread, this.surlignees)
  }

  async marquerVues() {
    if (!this.unread) return
    this.surlignees = this.unread
    this.unread = 0
    this.ecartee = true
    try { await api.changelogSeen() } catch { /* la pastille reviendra au prochain chargement */ }
  }
}

export const nouveautes = new Nouveautes()
