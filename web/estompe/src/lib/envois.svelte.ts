import type { DraftFile } from './drafts.svelte'
import type { ConvKey, Message } from './types'

export interface Envoi {
  id: string
  key: ConvKey
  content: string
  fichiers: DraftFile[]
  reponse?: NonNullable<Message['reply_to']>
  created_at: string
  erreur?: string
  reseau?: boolean
}

const CLE = 'estompe.envois.'

export class Envois {
  liste = $state<Envoi[]>([])
  private files = new Map<ConvKey, Promise<void>>()
  private compte = ''

  constructor(private poster: (e: Envoi) => Promise<unknown>, private echec: (e: Envoi, erreur: unknown) => void) {}

  de(key: ConvKey): Envoi[] {
    return this.liste.filter((e) => e.key === key)
  }

  ajouter(e: Envoi) {
    this.liste.push(e)
    this.garder()
    return this.lancer(e.id)
  }

  relancer(id: string) {
    const e = this.liste.find((x) => x.id === id)
    if (!e?.erreur) return
    e.erreur = undefined
    e.reseau = undefined
    return this.lancer(id)
  }

  relancerReseau() {
    for (const e of this.liste.filter((x) => x.reseau)) void this.relancer(e.id)
  }

  retirer(id: string) {
    const e = this.liste.find((x) => x.id === id)
    if (!e) return
    for (const f of e.fichiers) if (f.preview) URL.revokeObjectURL(f.preview)
    this.liste = this.liste.filter((x) => x.id !== id)
    this.garder()
  }

  confirmer(messages: Message[]) {
    if (this.liste.length) for (const m of messages) if (m.envoi_id) this.retirer(m.envoi_id)
  }

  restaurer(compte: string) {
    if (this.compte === compte) return
    this.compte = compte
    try {
      this.liste = (JSON.parse(localStorage.getItem(CLE + compte) ?? '[]') as Envoi[]).map((e) => ({ ...e, erreur: e.erreur ?? "L'envoi a été interrompu." }))
    } catch { this.liste = [] }
  }

  private lancer(id: string): Promise<void> {
    const key = this.liste.find((x) => x.id === id)!.key
    const suite = (this.files.get(key) ?? Promise.resolve()).then(async () => {
      const e = this.liste.find((x) => x.id === id)
      if (!e) return
      try {
        await this.poster(e)
        this.retirer(id)
      } catch (err) {
        if (!this.liste.some((x) => x.id === id)) return
        this.echec(e, err)
        this.garder()
      }
    })
    this.files.set(key, suite)
    return suite
  }

  private garder() {
    if (!this.compte) return
    try {
      if (!this.liste.length) return localStorage.removeItem(CLE + this.compte)
      localStorage.setItem(CLE + this.compte, JSON.stringify(this.liste.map((e) => ({ ...e, fichiers: e.fichiers.map(({ key, id, name, size, video }) => ({ key, id, name, size, video })) }))))
    } catch { /* stockage indisponible */ }
  }
}
