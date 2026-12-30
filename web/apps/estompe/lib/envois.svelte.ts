import { ENVOI, persistFiles, type DraftFile } from './drafts.svelte'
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
  definitif?: boolean
  attendre?: number
}

const CLE = 'estompe.envois.'

export class Envois {
  liste = $state<Envoi[]>([])
  private files = new Map<ConvKey, Promise<void>>()
  private compte = ''

  constructor(private poster: (e: Envoi) => Promise<unknown>, private echec: (e: Envoi, erreur: unknown) => void, private preparer: (e: Envoi) => Promise<unknown> = async () => {}) {}

  de(key: ConvKey): Envoi[] {
    return this.liste.filter((e) => e.key === key)
  }

  ajouter(e: Envoi) {
    const attendus = e.fichiers.filter((f) => !f.id && f.file).map((f) => f.file!)
    if (attendus.length) void persistFiles(ENVOI + e.id, attendus)
    this.liste.push(e)
    this.garder()
    return this.lancer(e.id)
  }

  relancer(id: string) {
    const e = this.liste.find((x) => x.id === id)
    if (!e?.erreur) return
    e.erreur = undefined
    e.reseau = undefined
    e.definitif = undefined
    e.attendre = undefined
    return this.lancer(id)
  }

  relancerReseau() {
    for (const e of this.liste.filter((x) => x.reseau)) void this.relancer(e.id)
  }

  retirer(id: string) {
    const e = this.liste.find((x) => x.id === id)
    if (!e) return
    for (const f of e.fichiers) if (f.preview) URL.revokeObjectURL(f.preview)
    if (e.fichiers.length) void persistFiles(ENVOI + id, [])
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

  private async lancer(id: string): Promise<void> {
    const e = this.liste.find((x) => x.id === id)!
    if (e.fichiers.some((f) => !f.id)) {
      try {
        await this.preparer(e)
        this.garder()
      } catch (err) { return this.rater(id, err) }
    }
    return this.enfiler(id, e.key)
  }

  private rater(id: string, err: unknown) {
    const e = this.liste.find((x) => x.id === id)
    if (!e) return
    this.echec(e, err)
    this.garder()
  }

  private enfiler(id: string, key: ConvKey): Promise<void> {
    const suite = (this.files.get(key) ?? Promise.resolve()).then(async () => {
      const e = this.liste.find((x) => x.id === id)
      if (!e) return
      try {
        await this.poster(e)
        this.retirer(id)
      } catch (err) {
        this.rater(id, err)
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
