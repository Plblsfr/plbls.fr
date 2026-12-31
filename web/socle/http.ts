import { config } from './lib/config'
import { debug } from './lib/debuglog.svelte'

export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string, public data: Record<string, unknown> = {}) {
    super(message)
  }
}

type TokenProvider = () => Promise<string | null> | string | null
let tokenProvider: TokenProvider | null = null
let onUnauthorized: (() => void) | null = null
let onUpgradeRequired: ((message: string) => void) | null = null
let clientPlatform = ''
const isolees = new Map<string, TokenProvider>()

export const isoler = (base: string, jeton: TokenProvider) => void isolees.set(base, jeton)

/** Application Windows : jeton d'accès obtenu par PKCE, envoyé en Bearer. Sur le web, le cookie de session suffit. */
export function setTokenProvider(p: TokenProvider | null) { tokenProvider = p }
/** Vrai en mode Bearer (app Windows) : les <img> ne peuvent pas envoyer l'en-tête, il faut télécharger le fichier. */
export const usesBearer = () => tokenProvider !== null
export const signalerSansSession = () => onUnauthorized?.()
export function setUnauthorizedHandler(h: (() => void) | null) { onUnauthorized = h }
/** Appelé quand l'API refuse la version de l'app (426) : l'app affiche l'écran « Mise à jour requise ». */
export function setUpgradeHandler(h: ((message: string) => void) | null) { onUpgradeRequired = h }
/** Plateforme déclarée à l'API avec la version (en-têtes X-Estompe-Platform et X-Estompe-Version). */
export function setClientPlatform(p: string) { clientPlatform = p }

export async function headers(json: boolean, base?: string): Promise<Record<string, string>> {
  const h: Record<string, string> = {}
  const isolee = base === undefined ? undefined : isolees.get(base)
  if (clientPlatform && !isolee) { h['X-Estompe-Platform'] = clientPlatform; h['X-Estompe-Version'] = __APP_VERSION__ }
  if (json) h['Content-Type'] = 'application/json'
  const fournisseur = isolee ?? tokenProvider
  const t = fournisseur ? await fournisseur() : null
  if (t) h.Authorization = `Bearer ${t}`
  return h
}

const DELAI = 30_000
const DELAI_ENVOI = 300_000
const DELAI_SECOND_ESSAI = 10_000

export interface OptionsAppel { discret?: boolean; delai?: number; signal?: AbortSignal; cache?: RequestCache; keepalive?: boolean }

function premiereReponse(demander: (signal: AbortSignal) => Promise<Response>): Promise<Response> {
  return new Promise((ok, ko) => {
    const essais: AbortController[] = []
    let minuterie: ReturnType<typeof setTimeout> | undefined
    let fini = false
    const partir = () => {
      const essai = new AbortController()
      essais.push(essai)
      setTimeout(() => essai.abort(new DOMException('', 'TimeoutError')), DELAI)
      const finir = (suite: () => void) => {
        if (fini) return
        fini = true
        clearTimeout(minuterie)
        suite()
        for (const e of essais) if (e !== essai) e.abort()
      }
      demander(essai.signal).then((r) => finir(() => ok(r)), (e) => finir(() => ko(e)))
      if (essais.length * DELAI_SECOND_ESSAI < DELAI) minuterie = setTimeout(partir, DELAI_SECOND_ESSAI)
    }
    partir()
  })
}

export async function call(base: string, method: string, path: string, body?: unknown, options: OptionsAppel = {}, insister = false): Promise<Response> {
  const brut = body instanceof Blob
  const attempt = () => insister ? premiereReponse(demander) : demander(options.signal ?? AbortSignal.timeout(options.delai ?? (brut || body instanceof FormData ? DELAI_ENVOI : DELAI)))
  const demander = async (signal: AbortSignal) => {
    const h = await headers(body !== undefined && !brut && !(body instanceof FormData), base)
    const init: RequestInit = { method, credentials: isolees.has(base) ? 'omit' : 'include', headers: h, cache: options.cache, keepalive: options.keepalive, signal }
    if (brut) { h['Content-Type'] = body.type; init.body = body }
    else if (body instanceof FormData) init.body = body
    else if (body !== undefined) init.body = JSON.stringify(body)
    return fetch(base + path, init).catch((e) => {
      if (e instanceof DOMException && e.name === 'AbortError') throw e
      debug.log('error', 'réseau', `${method} ${path.split('?')[0]} ✗ ${e}`)
      if (e instanceof DOMException && e.name === 'TimeoutError') throw new ApiError(0, 'timeout', 'Le serveur ne répond pas.')
      throw e
    })
  }
  let res = await attempt()
  // Un 401 isolé peut venir d'un jeton expiré en route ou d'un cookie renouvelé : on réessaie une fois avant de conclure.
  if (res.status === 401 && !options.discret) res = await attempt()
  // 429 sur une lecture : une seule relance, après le délai du serveur (jamais pour une action de la personne, qui l'indique et la laisse réessayer)
  if (res.status === 429 && method === 'GET') {
    await new Promise((r) => setTimeout(r, Math.min(Math.max(Number(res.headers.get('Retry-After')) || 1, 1), 30) * 1000))
    res = await attempt()
  }
  debug.log(res.ok ? 'info' : 'warn', 'réseau', `${method} ${path.split('?')[0]} → ${res.status}`)
  if (!res.ok) {
    let code = 'http_' + res.status
    let msg = res.statusText
    let data: Record<string, unknown> = {}
    try {
      const e = await res.json()
      code = e.error ?? code
      msg = e.message ?? msg
      if (e && typeof e === 'object') data = e
    } catch { /* corps non JSON */ }
    debug.log('warn', 'réseau', `${method} ${path.split('?')[0]} ✗ ${code} : ${msg}`)
    if (res.status === 401 && !options.discret && !isolees.has(base)) signalerSansSession()
    if (res.status === 426 && base === config.apiUrl) onUpgradeRequired?.(msg)
    throw new ApiError(res.status, code, msg, data)
  }
  return res
}

export async function requestAt<T>(base: string, method: string, path: string, body?: unknown, options?: OptionsAppel): Promise<T> {
  const res = await call(base, method, path, body, options, method === 'GET' && !options?.signal && !options?.delai)
  if (res.status === 204) return undefined as T
  const ct = res.headers.get('Content-Type') ?? ''
  return (ct.includes('json') ? res.json() : undefined) as Promise<T>
}

export async function fluxAt(base: string, path: string, signal: AbortSignal): Promise<ReadableStream<Uint8Array>> {
  const res = await call(base, 'GET', path, undefined, { signal })
  if (!res.body) throw new ApiError(0, 'stream', 'Flux indisponible.')
  return res.body
}

export function nomDeFichier(disposition: string | null, defaut: string): string {
  const etendu = /filename\*=UTF-8''([^;]+)/i.exec(disposition ?? '')
  if (etendu) { try { return decodeURIComponent(etendu[1]) } catch { return defaut } }
  return /filename="?([^";]+)"?/i.exec(disposition ?? '')?.[1] ?? defaut
}

export async function fichierAt(base: string, path: string, defaut: string, options?: OptionsAppel): Promise<{ blob: Blob; nom: string }> {
  const res = await call(base, 'GET', path, undefined, options)
  return { blob: await res.blob(), nom: nomDeFichier(res.headers.get('Content-Disposition'), defaut) }
}
