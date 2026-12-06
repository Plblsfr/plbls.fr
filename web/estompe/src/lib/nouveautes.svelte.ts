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

export const decouperLigne = (ligne: string): { sujet: string; texte: string } => {
  const m = /^([^:]{1,24}?)\s+:\s+(.+)$/s.exec(ligne)
  return m ? { sujet: m[1].trim(), texte: m[2].charAt(0).toUpperCase() + m[2].slice(1) } : { sujet: '', texte: ligne }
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
