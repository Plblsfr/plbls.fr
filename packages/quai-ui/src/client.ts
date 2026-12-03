import { estErreurApi, type ClientQuai, type MethodeQuai } from './hote'

export class ErreurQuai extends Error {
  constructor(public status: number, public code: string, message: string, public data: Record<string, unknown> = {}) {
    super(message)
  }
}

export interface OptionsClientFetch {
  base: string
  entetes?: () => Record<string, string> | Promise<Record<string, string>>
  credentials?: RequestCredentials
  delai?: number
  surNonAutorise?: (erreur: ErreurQuai) => void
}

export const DELAI_FICHIER = 6 * 3600_000

export function clientFetch(o: OptionsClientFetch): ClientQuai {
  const appel = async (methode: MethodeQuai, chemin: string, corps: unknown, signal?: AbortSignal) => {
    const h: Record<string, string> = { ...(await o.entetes?.()) }
    const brut = corps instanceof Blob
    if (brut) h['Content-Type'] = corps.type || 'application/octet-stream'
    else if (corps !== undefined) h['Content-Type'] = 'application/json'
    const init: RequestInit = { method: methode, headers: h, signal: signal ?? AbortSignal.timeout(brut ? DELAI_FICHIER : (o.delai ?? 30_000)) }
    if (o.credentials) init.credentials = o.credentials
    if (brut) init.body = corps
    else if (corps !== undefined) init.body = JSON.stringify(corps)
    const res = await fetch(o.base + chemin, init).catch((e) => {
      if (e instanceof DOMException && e.name === 'TimeoutError') throw new ErreurQuai(0, 'timeout', 'Le serveur ne répond pas.')
      throw e
    })
    if (!res.ok) {
      let code = `http_${res.status}`
      let message = res.statusText
      let data: Record<string, unknown> = {}
      try {
        const e = await res.json()
        if (e && typeof e === 'object') { data = e; code = e.error ?? code; message = e.message ?? message }
      } catch {}
      const erreur = new ErreurQuai(res.status, code, message, data)
      if (res.status === 401) o.surNonAutorise?.(erreur)
      throw erreur
    }
    return res
  }
  return {
    async requete<T>(methode: MethodeQuai, chemin: string, corps?: unknown) {
      const res = await appel(methode, chemin, corps)
      if (res.status === 204) return undefined as T
      return ((res.headers.get('Content-Type') ?? '').includes('json') ? res.json() : undefined) as Promise<T>
    },
    async flux(chemin: string, signal: AbortSignal) {
      const res = await appel('GET', chemin, undefined, signal)
      if (!res.body) throw new ErreurQuai(0, 'stream', 'Flux indisponible.')
      return res.body
    },
  }
}

export function messageErreur(e: unknown, defaut = 'Une erreur est survenue'): string {
  if (estErreurApi(e)) {
    const { status, message } = e
    if (status === 429) return 'Trop de demandes, patientez quelques secondes.'
    if (status === 0 || status >= 500) return defaut
    return message || defaut
  }
  if (e instanceof TypeError) return 'Connexion au serveur impossible.'
  return defaut
}
