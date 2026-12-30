import { api } from './api'
import { messageOf } from '../../../socle/lib/ui'
import type { ChangelogEntry, ChangelogInput, EtapeBienvenue } from './types'

export const RUBRIQUES = [
  { cle: 'new', titre: 'Nouveautés' },
  { cle: 'improvements', titre: 'Améliorations' },
  { cle: 'fixes', titre: 'Corrections' },
] as const satisfies readonly { cle: keyof Pick<ChangelogInput, 'new' | 'improvements' | 'fixes'>; titre: string }[]

export const titreNote = (n: Pick<ChangelogEntry, 'version' | 'title'>): string =>
  n.title || (n.version ? `Plbls ${n.version}` : 'Mise à jour')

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
export type EtapeEdition = { id: number; titre: string; texte: string }
export type Brouillon = {
  version: string; title: string; intro: string; warning: string; une: UneEdition[]; lignes: LigneEdition[]
  style: ChangelogInput['style']; big_number: string; illustration: string; bienvenue: boolean; etapes: EtapeEdition[]
}

let compteur = 0
export const nouvelId = (): number => ++compteur
export const ligneVide = (rubrique: Rubrique = 'new', sujet = ''): LigneEdition => ({ id: nouvelId(), rubrique, sujet, texte: '' })
export const UNE_MAX = 3
export const ETAPES_MAX = 4
export const ILLUSTRATION_MAX = 60_000
export const etapeVide = (): EtapeEdition => ({ id: nouvelId(), titre: '', texte: '' })

export const ILLUSTRATION_DEFAUT = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 230">
  <g fill="#fde8ef" opacity=".55"><circle cx="30" cy="20" r="1.6"/><circle cx="96" cy="44" r="1.2"/><circle cx="330" cy="30" r="1.8"/><circle cx="386" cy="70" r="1.4"/><circle cx="56" cy="100" r="1.3"/><circle cx="300" cy="110" r="1.5"/></g>
  <path d="M0 230L0 180L70 130L120 165L190 90L250 145L300 115L420 190L420 230Z" fill="#3a3550"/>
  <path d="M190 90L172 108L184 112L196 104L208 112L216 106ZM70 130L56 140L66 144L76 138L86 142ZM300 115L286 125L298 128L310 124Z" fill="#fbf3ea"/>
  <path d="M0 230L0 210L90 185L170 200L260 178L340 196L420 210L420 230Z" fill="#fbf3ea" opacity=".92"/>
  <g transform="translate(162 0) scale(.375)">
    <path fill="#3a3550" stroke="#fde8ef" stroke-width="4" stroke-linejoin="round" d="M52 26L100 70L60 98ZM196 98L156 70L204 26ZM58 44L90 72L64 90ZM192 90L166 72L198 44ZM104 118L80 126L60 98L100 70ZM156 70L196 98L176 126L152 118ZM80 126L58 160L26 152L60 98ZM196 98L230 152L198 160L176 126ZM90 198L38 194L58 160L80 126ZM176 126L198 160L218 194L166 198ZM96 150L80 126L104 118ZM152 118L176 126L160 150ZM80 126L96 150L112 176L110 214L90 198ZM166 198L146 214L144 176L160 150L176 126ZM38 194L90 198L110 214L80 212ZM176 212L146 214L166 198L218 194Z"/>
    <path fill="#fde8ef" d="M128 112L104 118L100 70L128 60ZM128 60L156 70L152 118L128 112ZM104 118L128 112L128 176L112 176ZM144 176L128 176L128 112L152 118ZM104 118L112 176L96 150ZM160 150L144 176L152 118ZM112 176L128 176L128 234L110 214ZM146 214L128 234L128 176L144 176Z"/>
    <path fill="#101010" d="M110 168L128 164L128 190ZM128 190L128 164L146 168Z"/>
    <circle cx="96" cy="130" r="10" fill="#101010"/><circle cx="160" cy="130" r="10" fill="#101010"/><circle cx="99" cy="126" r="3.5" fill="#fff"/><circle cx="157" cy="126" r="3.5" fill="#fff"/>
    <path d="M128 190Q120 204 104 198M128 190Q136 204 152 198" fill="none" stroke="#3a3550" stroke-width="6" stroke-linecap="round"/>
  </g>
</svg>`

export const imageIllustration = (svg: string): string => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg.trim() || ILLUSTRATION_DEFAUT)}`

export const illustrationValide = (svg: string): boolean => {
  const s = svg.trim().toLowerCase()
  return !s || (s.startsWith('<svg') && !s.includes('<script') && !s.includes('<foreignobject') && s.length <= ILLUSTRATION_MAX)
}
export const LIGNE_CONSEILLEE = 140

export const versBrouillon = (n: Partial<Contenu>): Brouillon => {
  const lignes = RUBRIQUES.flatMap(({ cle }) => (n[cle] ?? []).map((l) => ({ id: nouvelId(), rubrique: cle, ...decouperLigne(l) })))
  return {
    version: n.version ?? '', title: n.title ?? '', intro: n.intro ?? '', warning: n.warning ?? '',
    une: (n.highlights ?? []).map((l) => { const d = decouperLigne(l, 80); return { id: nouvelId(), titre: d.sujet || l, texte: d.sujet ? d.texte : '' } }),
    lignes: lignes.length ? lignes : [ligneVide()],
    style: n.style ?? 'standard', big_number: n.big_number ?? '', illustration: n.illustration ?? '',
    bienvenue: !!n.welcome?.length, etapes: (n.welcome ?? []).map((e) => ({ id: nouvelId(), titre: e.title, texte: e.text })),
  }
}

export const depuisBrouillon = (b: Brouillon): Contenu => {
  const ligne = (l: LigneEdition) => { const sujet = l.sujet.trim(); const texte = l.texte.trim(); return sujet && sujet.toLowerCase() !== 'général' ? `${sujet} : ${texte}` : texte }
  const rubrique = (cle: Rubrique) => b.lignes.filter((l) => l.rubrique === cle && l.texte.trim()).map(ligne)
  return {
    version: b.version.trim(), title: b.title.trim(), intro: b.intro.trim(), warning: b.warning.trim(),
    highlights: b.une.filter((u) => u.titre.trim()).map((u) => (u.texte.trim() ? `${u.titre.trim()} : ${u.texte.trim()}` : u.titre.trim())),
    new: rubrique('new'), improvements: rubrique('improvements'), fixes: rubrique('fixes'),
    style: b.style, big_number: b.style === 'majeure' ? b.big_number.trim() : '', illustration: b.style === 'majeure' ? b.illustration.trim() : '',
    welcome: b.bienvenue ? b.etapes.map((e) => ({ title: e.titre.trim(), text: e.texte.trim() })).filter((e) => e.title || e.text) : [],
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

const etapesImportees = (v: unknown): EtapeBienvenue[] => {
  if (v === undefined || v === null) return []
  if (!Array.isArray(v)) throw new Error('« welcome » doit être une liste d\'étapes')
  return v.map((e, i) => {
    if (!e || typeof e !== 'object') throw new Error(`« welcome » : l'étape ${i + 1} doit avoir un titre et un texte`)
    const o = e as Record<string, unknown>
    return { title: chaine(o.title, 'welcome.title'), text: chaine(o.text, 'welcome.text') }
  })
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
      style: o.style === 'majeure' ? 'majeure' : 'standard', big_number: chaine(o.big_number, 'big_number'), illustration: chaine(o.illustration, 'illustration'),
      welcome: etapesImportees(o.welcome),
    })
  }
  const n: Contenu = { version: '', title: '', intro: '', warning: '', highlights: [], new: [], improvements: [], fixes: [], style: 'standard', big_number: '', illustration: '', welcome: [] }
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

const CLE_ACCUEIL = 'plbls.bienvenue.vues'
const CLE_ANNONCE = 'plbls.nouveautes.ecartees'
const lireVues = (cle: string): string[] => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(cle) ?? '[]')
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []
  } catch { return [] }
}
const garderVues = (cle: string, vues: string[]) => {
  try { localStorage.setItem(cle, JSON.stringify(vues)) } catch { return }
}

class Nouveautes {
  entries = $state.raw<ChangelogEntry[]>([])
  unread = $state(0)
  chargees = $state(false)
  erreur = $state('')
  private surlignees = $state(0)

  private accueillies = $state<string[]>(lireVues(CLE_ACCUEIL))
  private ecartees = $state<string[]>(lireVues(CLE_ANNONCE))

  get derniere(): ChangelogEntry | undefined {
    return this.unread ? this.entries[0] : undefined
  }

  get annonce(): ChangelogEntry | undefined {
    const n = this.derniere
    return n && !this.ecartees.includes(n.id) ? n : undefined
  }

  ecarter(id: string) {
    this.ecartees = [...this.ecartees, id].slice(-20)
    garderVues(CLE_ANNONCE, this.ecartees)
  }

  get bienvenue(): ChangelogEntry | undefined {
    return this.entries.slice(0, this.unread).find((n) => n.welcome?.length && !this.accueillies.includes(n.id))
  }

  accueillir(id: string) {
    this.accueillies = [...this.accueillies, id].slice(-20)
    garderVues(CLE_ACCUEIL, this.accueillies)
  }

  async load() {
    try {
      const c = await api.changelog()
      this.entries = Array.isArray(c.entries) ? c.entries : []
      this.unread = c.unread
      this.chargees = true
      this.erreur = ''
    } catch (e) { this.erreur = messageOf(e, 'Impossible de lire les nouveautés pour le moment.') }
  }

  estNouvelle(index: number): boolean {
    return index < Math.max(this.unread, this.surlignees)
  }

  async marquerVues() {
    if (!this.unread) return
    this.surlignees = this.unread
    this.unread = 0
    try { await api.changelogSeen() } catch { /* la pastille reviendra au prochain chargement */ }
  }
}

export const nouveautes = new Nouveautes()
