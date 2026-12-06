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
  return m ? { sujet: m[1].trim(), texte: m[2].charAt(0).toUpperCase() + m[2].slice(1) } : { sujet: '', texte: ligne }
}

export type Rubrique = (typeof RUBRIQUES)[number]['cle']
export type Groupe = { sujet: string; lignes: { rubrique: Rubrique; texte: string }[] }

export const parSujet = (n: Pick<ChangelogInput, 'new' | 'improvements' | 'fixes'>): Groupe[] => {
  const groupes = new Map<string, Groupe>()
  for (const { cle } of RUBRIQUES) {
    for (const l of n[cle]) {
      const d = decouperLigne(l)
      const sujet = d.sujet || 'Général'
      const g = groupes.get(sujet.toLowerCase()) ?? { sujet, lignes: [] }
      g.lignes.push({ rubrique: cle, texte: d.texte })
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
  const autres = [...n.new, ...n.improvements, ...n.fixes].map((l) => decouperLigne(l).texte)
  return n.intro || [...titres, ...autres].slice(0, 2).join(' · ')
}

export const lignes = (texte: string): string[] => texte.split('\n').map((l) => l.trim()).filter(Boolean)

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
