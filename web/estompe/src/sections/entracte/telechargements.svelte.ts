import { ApiError, ENTRACTE_URL, filmsApi, requestAt } from '../../lib/api'
import { platform, platformReady } from '../../lib/platform'
import { refusedCodecs, support, type FilmItem, type Quality } from './films'
import { racineNavigateur, stockageOpfs, type Stockage } from './stockage'
import {
  apresRenouvellement, cleAffiche, cleFichier, cleSousTitre, depuisPreparation, ecrireIndex, estimation, expire, lireIndex, lisible, trierTelechargements,
  type Preparation, type Renouvellement, type Telechargement,
} from './telechargements'

export const TOUR_MS = 2000
const store = () => { try { return localStorage } catch { return null } }
const absolue = (url: string) => (/^https?:/.test(url) ? url : `${ENTRACTE_URL}${url}`)
const lireSupport = () => {
  try {
    const v = document.createElement('video')
    return support((m) => v.canPlayType(m), refusedCodecs(store()))
  } catch { return { containers: [], video: [], audio: [] } }
}

export const telechargementsApi = {
  demander: (id: string, quality: Quality, audio: number) =>
    requestAt<Preparation>(ENTRACTE_URL, 'POST', `/titles/${encodeURIComponent(id)}/download`, { quality, audio, support: lireSupport() }),
  preparation: (id: string) => requestAt<Preparation>(ENTRACTE_URL, 'GET', `/downloads/${encodeURIComponent(id)}`),
  renouveler: (titles: string[]) => requestAt<Renouvellement>(ENTRACTE_URL, 'POST', '/downloads/renew', { titles }),
}

export class HorsLigne {
  liste = $state<Telechargement[]>([])
  private minuterie: ReturnType<typeof setInterval> | null = null
  private enTour: Promise<void> | null = null
  private ecoute = false

  constructor(private stockage: Stockage = stockageOpfs(racineNavigateur), private api = telechargementsApi, private maintenant = () => Date.now()) {}

  charger() {
    this.liste = lireIndex(store())
    return this
  }

  get tries() { return trierTelechargements(this.liste) }

  get lisibles() { return this.liste.filter((t) => lisible(t, this.maintenant())) }

  get actifs() { return this.liste.filter((t) => t.etat === 'preparation' || t.etat === 'telechargement') }

  de(id: string) { return this.liste.find((t) => t.id === id) }

  private enregistrer(liste: Telechargement[]) {
    this.liste = liste
    ecrireIndex(store(), liste)
    this.signaler()
  }

  private maj(id: string, f: (t: Telechargement) => Telechargement) {
    this.enregistrer(this.liste.map((t) => (t.id === id ? f(t) : t)))
  }

  private signaler() {
    if (!platformReady()) return
    const actifs = this.actifs
    const suivi = platform.telechargements
    if (!suivi) return
    if (!actifs.length) { suivi.suivre(null); return }
    const total = actifs.reduce((s, t) => s + (t.taille ?? t.estimee), 0)
    const recu = actifs.reduce((s, t) => s + (t.etat === 'telechargement' ? t.recu : 0), 0)
    suivi.suivre({ titre: actifs.length > 1 ? `${actifs.length} titres` : actifs[0].item.title, avancement: total > 0 ? recu / total : 0, restants: actifs.length })
  }

  demarrer() {
    if (!this.ecoute && typeof window !== 'undefined') {
      this.ecoute = true
      window.addEventListener('online', () => { void this.renouveler(); void this.synchroniser(); this.relancer() })
    }
    this.relancer()
    void this.renouveler()
    void this.synchroniser()
  }

  arreter() {
    if (this.minuterie) clearInterval(this.minuterie)
    this.minuterie = null
  }

  private relancer() {
    if (!this.actifs.length || this.minuterie) return
    this.minuterie = setInterval(() => void this.tour(), TOUR_MS)
    void this.tour()
  }

  async ajouter(item: FilmItem, quality: Quality, audio = 0) {
    const p = await this.api.demander(item.id, quality, audio)
    const existant = this.de(item.id)
    if (existant) this.stockage.arreter(cleFichier(item.id))
    if (existant && (existant.quality !== quality || existant.audio !== audio)) await this.stockage.retirer(cleFichier(item.id))
    const t: Telechargement = depuisPreparation({
      id: item.id, item: { ...item, progress: item.progress ?? null }, quality, audio, preparation: p.id, etat: 'preparation', avancement: 0, recu: 0, taille: null,
      estimee: p.estimated_size || estimation(item.duration, quality), url: null, sousTitres: [], affiche: false, expire: null,
      ajoute: new Date(this.maintenant()).toISOString(), erreur: null, position: item.progress && !item.progress.seen ? item.progress.position : 0, aEnvoyer: false,
    }, p)
    this.enregistrer([...this.liste.filter((x) => x.id !== item.id), t])
    void this.stockage.conserver()
    this.relancer()
    return t
  }

  async retirer(id: string) {
    const t = this.de(id)
    if (!t) return
    await this.stockage.retirer(cleFichier(id))
    for (const s of t.sousTitres) await this.stockage.retirer(cleSousTitre(id, s.n))
    await this.stockage.retirer(cleAffiche(id))
    this.enregistrer(this.liste.filter((x) => x.id !== id))
  }

  async reessayer(id: string) {
    const t = this.de(id)
    if (!t) return
    await this.ajouter(t.item, t.quality, t.audio)
  }

  tour(): Promise<void> {
    if (this.enTour) return this.enTour
    if (typeof navigator !== 'undefined' && navigator.onLine === false) return Promise.resolve()
    this.enTour = (async () => {
      try {
        for (const t of this.actifs) await this.avancer(t)
      } finally {
        this.enTour = null
        if (!this.actifs.length) this.arreter()
        this.signaler()
      }
    })()
    return this.enTour
  }

  private async avancer(t: Telechargement) {
    if (t.etat === 'preparation') {
      let p: Preparation
      try { p = await this.api.preparation(t.preparation) } catch (e) {
        if (e instanceof ApiError && e.status === 404) await this.reessayer(t.id).catch(() => {})
        return
      }
      const suite = depuisPreparation(t, p)
      this.maj(t.id, () => suite)
      if (suite.etat === 'telechargement') await this.recuperer(suite)
      return
    }
    const etat = await this.stockage.etat(cleFichier(t.id))
    const total = t.taille ?? 0
    if (etat && total > 0 && etat.recu >= total && !etat.enCours) {
      await this.annexes(t)
      this.maj(t.id, (x) => ({ ...x, etat: 'pret', recu: total, avancement: 1, url: null }))
      return
    }
    if (etat?.enCours) { this.maj(t.id, (x) => ({ ...x, recu: etat.recu })); return }
    if (etat?.erreur && /HTTP (401|403|404)/.test(etat.erreur)) {
      this.maj(t.id, (x) => ({ ...x, etat: 'preparation', recu: etat.recu }))
      return
    }
    await this.recuperer({ ...t, recu: etat?.recu ?? t.recu })
  }

  private async recuperer(t: Telechargement) {
    if (!t.url || !t.taille) return
    this.stockage.demarrer(cleFichier(t.id), absolue(t.url), t.taille)
  }

  private async annexes(t: Telechargement) {
    const base = t.url ? absolue(t.url) : null
    if (base) {
      for (const s of t.sousTitres) {
        const r = await fetch(`${base}/sub/${s.n}`).catch(() => null)
        if (r?.ok) await r.blob().then((b) => this.stockage.ecrire(cleSousTitre(t.id, s.n), b)).catch(() => {})
      }
    }
    if (t.item.poster || t.item.series_id) {
      try {
        await this.stockage.ecrire(cleAffiche(t.id), await filmsApi.imageBlob(t.item.poster ? t.id : t.item.series_id!, 'poster', 342))
        this.maj(t.id, (x) => ({ ...x, affiche: true }))
      } catch { return }
    }
  }

  async renouveler() {
    const prets = this.liste.filter((t) => t.etat === 'pret')
    if (!prets.length) return
    try {
      const r = await this.api.renouveler(prets.map((t) => t.id))
      const { garder, retirer } = apresRenouvellement(this.liste, r)
      for (const t of retirer) await this.retirer(t.id)
      this.enregistrer(garder.filter((t) => this.de(t.id)))
    } catch (e) {
      if (e instanceof ApiError && e.status === 403 && e.code === 'forbidden') {
        for (const t of [...this.liste]) await this.retirer(t.id)
      }
    }
  }

  async source(id: string) {
    const t = this.de(id)
    if (!t || !lisible(t, this.maintenant())) return null
    return this.stockage.source(cleFichier(id))
  }

  async sousTitre(id: string, n: number) {
    const b = await this.stockage.lire(cleSousTitre(id, n))
    return b ? URL.createObjectURL(b) : null
  }

  async affiche(id: string) {
    const b = await this.stockage.lire(cleAffiche(id))
    return b ? URL.createObjectURL(b) : null
  }

  libre() { return this.stockage.libre() }

  noterPosition(id: string, position: number) {
    this.maj(id, (t) => ({ ...t, position, aEnvoyer: true }))
  }

  async synchroniser() {
    for (const t of this.liste.filter((x) => x.aEnvoyer)) {
      try {
        await filmsApi.progress(t.id, t.position, t.item.duration)
        this.maj(t.id, (x) => (x.position === t.position ? { ...x, aEnvoyer: false } : x))
      } catch { return }
    }
  }

  expire(id: string) {
    const t = this.de(id)
    return !!t && expire(t, this.maintenant())
  }
}

export const horsLigne = new HorsLigne().charger()
