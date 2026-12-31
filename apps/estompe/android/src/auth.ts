/** Connexion Android : Authorization Code + PKCE dans le navigateur système, redirection par schéma d'URL ; le refresh token vit côté Kotlin et n'arrive jamais ici. */
import { setTokenProvider } from '../../../../web/apps/estompe/lib/api'
import { config } from '../../../../web/socle/lib/config'
import { completeLogin, localSecretStore, TokenManager, type PendingLogin, type Tokens } from '../../crates/core/ts/desktop-auth'
import { duCompte, lireServeur } from '../../../../web/socle/lecture/serveur'
import type { AuthDriver, LecteurDriver } from '../../../../web/socle/lib/platform'
import { notify } from '../../../../web/socle/lib/ui'
import { browserLogin, diagnose, nativeFetch } from '../../crates/core/ts/tauri'
import { nativeBridge, nativeSession, type SessionCall, type SessionReply } from './bridge'

const SECRET_KEY = 'refresh-token'
const PENDING_KEY = 'connexion-en-cours'
const PENDING_TTL_MS = 10 * 60_000

/** La redirection passe par un schéma d'URL (un serveur loopback ne survit pas à la mise en arrière-plan de l'app). */
const REDIRECT = 'fr.plbls.estompe:/callback'

const LEEWAY_MS = 30_000

const failure = (r: SessionReply) => Object.assign(new Error(r.error || `HTTP ${r.status}`), { status: r.status })

/** Le refresh token vit côté Kotlin, que les actions des notifications utilisent aussi (il tourne à chaque usage, une seule copie) : le front n'en reçoit que des jetons d'accès. */
export class NativeTokens implements Tokens {
  private access: string | null = null
  private expiresAt = 0
  private inflight: Promise<string | null> | null = null

  constructor(private call: SessionCall, private issuer?: string, private now: () => number = Date.now) {}

  private get cible() { return this.issuer ? { serveur: true as const } : {} }

  private accept(r: SessionReply): string | null {
    this.access = r.access_token || null
    this.expiresAt = this.now() + (r.expires_in ?? 0) * 1000
    return this.access
  }

  async loginWithCode(code: string, verifier: string, redirectUri: string) {
    const r = await this.call({ op: 'login', code, verifier, redirectUri, ...this.cible, ...(this.issuer ? { issuer: this.issuer } : {}) })
    if (r.status !== 200 || !r.access_token) throw failure(r)
    this.accept(r)
  }

  getAccessToken(): Promise<string | null> {
    if (this.access && this.now() < this.expiresAt - LEEWAY_MS) return Promise.resolve(this.access)
    this.inflight ??= this.renew().finally(() => (this.inflight = null))
    return this.inflight
  }

  private async renew(): Promise<string | null> {
    const r = await this.call({ op: 'renew', ...this.cible })
    if (r.status === 200 && r.access_token) return this.accept(r)
    if (r.status === 400 || r.status === 401) { this.access = null; return null }
    if (this.access && this.now() < this.expiresAt) return this.access
    throw failure(r)
  }

  async logout() {
    this.access = null
    this.expiresAt = 0
    await this.call({ op: 'logout', ...this.cible })
  }
}

const queryOf = (url: string) => url.split('?')[1] ?? ''

/** Attend que le navigateur rouvre l'app avec la redirection ; renvoie sa query string. */
async function waitCallback(): Promise<string> {
  for (let i = 0; i < 1500; i++) { // 5 minutes
    const url = nativeBridge()?.takeAuthUrl()
    if (url) return queryOf(url)
    await new Promise((r) => setTimeout(r, 200))
  }
  throw new Error('délai de connexion dépassé')
}

function savePending(p: PendingLogin) {
  try { localStorage.setItem(PENDING_KEY, JSON.stringify({ ...p, at: Date.now() })) } catch {}
}

function takePending(): PendingLogin | null {
  try {
    const raw = localStorage.getItem(PENDING_KEY)
    localStorage.removeItem(PENDING_KEY)
    const p = raw ? JSON.parse(raw) : null
    return p && Date.now() - p.at < PENDING_TTL_MS ? { state: p.state, verifier: p.verifier, redirectUri: p.redirectUri, ...(p.issuer ? { issuer: p.issuer } : {}) } : null
  } catch {
    return null
  }
}

async function resumeLogin(m: Tokens) {
  const url = nativeBridge()?.takeAuthUrl()
  const pending = takePending()
  if (!url || !pending) return
  try {
    await completeLogin(pending.issuer ? serveurFilms(pending.issuer) : m, queryOf(url), pending)
  } catch (e) {
    notify.fail(`Connexion impossible : ${e instanceof Error ? e.message : String(e)}`)
  }
}

const jetons = (issuer: string, secret: string, serveur?: string): Tokens => {
  const call = nativeSession()
  return call ? new NativeTokens(call, serveur) : new TokenManager({ issuer, clientId: 'plbls-android', store: localSecretStore(secret), fetch: nativeFetch })
}

let films: { issuer: string; jetons: Tokens } | null = null
const serveurFilms = (issuer: string) => (films?.issuer === issuer ? films : (films = { issuer, jetons: jetons(issuer, `${SECRET_KEY}-serveur`, issuer) })).jetons
const connexion = (m: Tokens, o: { issuer: string; register: boolean; exigerEmetteur?: boolean }) => {
  nativeBridge()?.takeAuthUrl()
  return browserLogin(m, { ...o, clientId: 'plbls-android', redirectUri: REDIRECT, wait: waitCallback, onStart: savePending }).finally(takePending)
}

export const lecteur: LecteurDriver = {
  async jeton() {
    await resumed
    const s = lireServeur()
    return s && serveurFilms(s.issuer).getAccessToken()
  },
  connecter: (issuer) => connexion(serveurFilms(issuer), { issuer, register: false, exigerEmetteur: true }),
  async deconnecter() {
    const s = lireServeur()
    if (s && !duCompte(s.url)) await serveurFilms(s.issuer).logout()
  },
}

let manager: Tokens | null = null
let resumed: Promise<void> = Promise.resolve()

export const auth: AuthDriver = {
  setup() {
    if (manager) return
    const m = jetons(config.keycloakIssuer, SECRET_KEY)
    manager = m
    resumed = resumeLogin(m)
    setTokenProvider(async () => { await resumed; return manager!.getAccessToken() })
  },
  async login(register) {
    if (!manager) throw new Error('application Android non initialisée')
    await connexion(manager, { issuer: config.keycloakIssuer, register })
  },
  diagnose: () => diagnose(manager),
  logout: async () => {
    await lecteur.deconnecter().catch(() => {})
    await manager?.logout()
  },
}
