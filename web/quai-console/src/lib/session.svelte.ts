import { clientFetch, estErreurApi, type ClientQuai, type ErreurApiQuai, type QuaiMe } from '@plbls/quai-ui'
import { garderJeton, lireJeton, normaliserJeton, oublierJeton } from './jeton'
import { chargerStatut, type StatutConsole } from './statut'

export type EtatConsole = 'demarrage' | 'fermee' | 'connexion' | 'ouverte'

const RAFRAICHIR_FERMEE = 15_000
const RAFRAICHIR_OUVERTE = 60_000

export class SessionConsole {
  etat = $state<EtatConsole>('demarrage')
  statut = $state<StatutConsole | null>(null)
  erreurStatut = $state('')
  erreur = $state('')
  moi = $state<QuaiMe | null>(null)
  version = $state('')
  enCours = $state(false)
  private jeton = lireJeton()
  private minuteur: ReturnType<typeof setTimeout> | undefined
  readonly client: ClientQuai

  constructor(private chargerEtat: () => Promise<StatutConsole> = chargerStatut) {
    const brut = clientFetch({ base: '', entetes: (): Record<string, string> => (this.jeton ? { Authorization: `Bearer ${this.jeton}` } : {}), surNonAutorise: (e) => this.refuser(e) })
    const garde = <T>(p: Promise<T>) => p.catch((e: unknown) => { if (estErreurApi(e) && e.status === 403 && e.code === 'console_closed') this.fermer(e); throw e })
    this.client = { requete: (m, c, corps) => garde(brut.requete(m, c, corps)), flux: (c, s) => garde(brut.flux(c, s)) }
  }

  async demarrer() {
    await this.lireStatut()
    if (this.etat === 'fermee') return
    if (this.jeton) await this.verifier(this.jeton)
    else this.etat = 'connexion'
  }

  async relire() {
    const avant = this.etat
    await this.lireStatut()
    if (avant === 'fermee' && this.etat === 'demarrage') await this.verifier(this.jeton)
  }

  private async lireStatut() {
    clearTimeout(this.minuteur)
    try {
      this.statut = await this.chargerEtat()
      this.erreurStatut = ''
    } catch {
      this.erreurStatut = 'Quai ne répond pas : vérifiez le tunnel SSH vers 127.0.0.1:7420.'
    }
    if (this.statut && !this.statut.open) this.etat = 'fermee'
    else if (this.etat === 'fermee') this.etat = this.jeton ? 'demarrage' : 'connexion'
    this.minuteur = setTimeout(() => void this.relire(), this.etat === 'ouverte' ? RAFRAICHIR_OUVERTE : RAFRAICHIR_FERMEE)
  }

  async connecter(saisie: string) {
    const jeton = normaliserJeton(saisie)
    if (!jeton) { this.erreur = 'Jeton invalide : il commence par qc_ (sudo quai console jeton sur l’hôte).'; return false }
    return this.verifier(jeton)
  }

  private async verifier(jeton: string) {
    this.enCours = true
    this.erreur = ''
    this.jeton = jeton
    try {
      const [moi, sante] = await Promise.all([this.client.requete<QuaiMe>('GET', '/me'), this.client.requete<{ version?: string }>('GET', '/healthz').catch(() => undefined)])
      if (this.etat === 'fermee') return false
      this.moi = moi
      this.version = sante?.version ?? ''
      garderJeton(jeton)
      this.etat = 'ouverte'
      return true
    } catch (e) {
      if (this.etat === 'fermee') { garderJeton(jeton); return false }
      this.jeton = ''
      oublierJeton()
      this.etat = 'connexion'
      if (!this.erreur) this.erreur = estErreurApi(e) ? e.message || `Refus de Quai (${e.code})` : 'Quai ne répond pas : vérifiez le tunnel SSH vers 127.0.0.1:7420.'
      return false
    } finally {
      this.enCours = false
    }
  }

  private refuser(e: ErreurApiQuai) {
    this.erreur = e.code === 'unauthorized' ? 'Jeton refusé : vérifiez-le, ou créez-en un autre sur l’hôte (sudo quai console jeton), qui remplace le précédent.' : e.message || 'Jeton refusé.'
    if (this.etat === 'ouverte') this.oublier(this.erreur)
  }

  private fermer(e: ErreurApiQuai) {
    const s = this.statut
    this.statut = { open: false, reason: typeof e.data?.reason === 'string' ? e.data.reason : (s?.reason ?? 'connected'), message: e.message || (s?.message ?? ''), forced_until: null, checked_at: s?.checked_at ?? null, gateway: s?.gateway ?? null, aegis: s?.aegis ?? null, token: true, estompe: s?.estompe ?? null }
    this.etat = 'fermee'
    clearTimeout(this.minuteur)
    this.minuteur = setTimeout(() => void this.relire(), RAFRAICHIR_FERMEE)
  }

  oublier(erreur = '') {
    this.jeton = ''
    oublierJeton()
    this.moi = null
    this.erreur = erreur
    if (this.etat !== 'fermee') this.etat = 'connexion'
  }

  arreter() { clearTimeout(this.minuteur) }
}
