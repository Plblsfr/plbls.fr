import { ApiError, requestAt } from './api'

const CLE = 'taniere.appareil'

export interface Appareil { id: string; name: string; created_at: string; used_at: string | null }
interface Reponse { id: number; erreur?: string; nouvelle?: boolean; cle?: string; nom?: string; signature?: string }
interface Pont { postMessage: (texte: string) => void; onmessage: ((e: MessageEvent<string>) => void) | null }

const pont = () => (window as { taniereAppli?: Pont }).taniereAppli
const attentes = new Map<number, (r: Reponse) => void>()
let numero = 0

function demander(action: string, champs: Record<string, string> = {}): Promise<Reponse> {
  const p = pont()
  if (!p) return Promise.resolve({ id: 0, erreur: 'absente' })
  p.onmessage = (e) => {
    const r = JSON.parse(e.data) as Reponse
    attentes.get(r.id)?.(r)
    attentes.delete(r.id)
  }
  return new Promise((fin) => {
    attentes.set(++numero, fin)
    p.postMessage(JSON.stringify({ id: numero, action, ...champs }))
  })
}

export const dansLAppli = () => !!pont()
export const appareilIci = () => { try { return localStorage.getItem(CLE) } catch { return null } }
const oublierIci = () => { try { localStorage.removeItem(CLE) } catch { return } }

export async function verrouillerSiNouvelle(): Promise<boolean> {
  if (!dansLAppli() || !(await demander('ouverture')).nouvelle) return false
  await requestAt('', 'DELETE', '/api/verrou', undefined, { discret: true }).catch(() => {})
  return true
}

export async function ouvrirParEmpreinte(): Promise<boolean> {
  const id = appareilIci()
  if (!id || !dansLAppli()) return false
  const chemin = `/api/verrou/appareils/${encodeURIComponent(id)}`
  try {
    const { challenge } = await requestAt<{ challenge: string }>('', 'POST', `${chemin}/defi`)
    const r = await demander('signer', { defi: challenge })
    if (r.erreur === 'absente') oublierIci()
    if (!r.signature) return false
    await requestAt('', 'POST', `${chemin}/ouvrir`, { signature: r.signature })
    return true
  } catch (e) {
    if (e instanceof ApiError && e.status === 404) oublierIci()
    throw e
  }
}

export async function ajouterCeTelephone(): Promise<boolean> {
  const { cle, nom } = await demander('creer')
  if (!cle || !nom) return false
  const { id } = await requestAt<{ id: string }>('', 'POST', '/api/verrou/appareils', { key: cle, name: nom })
  localStorage.setItem(CLE, id)
  return true
}

export const listerAppareils = () => requestAt<Appareil[]>('', 'GET', '/api/verrou/appareils')

export async function retirerAppareil(id: string) {
  await requestAt('', 'DELETE', `/api/verrou/appareils/${encodeURIComponent(id)}`)
  if (id === appareilIci()) oublierIci()
}
