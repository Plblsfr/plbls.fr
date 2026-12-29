import { toast } from '../vendor/plbls-ui/plbls-ui.esm.min.js'
import { ApiError } from '../socle/http'
import { debug } from './debuglog.svelte'

const VISIBLES = 2
const DUREE = 5000
const DUREE_ACTION = 10_000

export interface ActionMessage { label: string; run: () => unknown }
type Genre = 'info' | 'succes' | 'erreur'
type Message = { genre: Genre; texte: string; nombre: number; panne: boolean; action?: ActionMessage; fin?: () => void; id: number | null }
let messages: Message[] = []

const erreurs = () => messages.filter((m) => m.genre === 'erreur')
const annonces = () => messages.filter((m) => m.genre !== 'erreur')

function cacher(m: Message) {
  const id = m.id
  m.id = null
  if (id !== null) toast.remove(id)
}

function finir(m: Message) {
  const { fin } = m
  m.fin = undefined
  fin?.()
}

function oublier(m: Message) {
  messages = messages.filter((x) => x !== m)
  cacher(m)
  finir(m)
}

function afficher() {
  for (const m of annonces().slice(0, -VISIBLES)) oublier(m)
  const vues = new Set([...annonces(), ...erreurs().slice(-VISIBLES)])
  for (const m of messages) if (!vues.has(m)) cacher(m)
  for (const m of vues) {
    if (m.id !== null) continue
    const { action } = m
    m.id = toast.show(m.nombre > 1 ? `${m.texte} (×${m.nombre})` : m.texte, m.genre, m.genre === 'erreur' ? 0 : action ? DUREE_ACTION : DUREE, {
      action: action && { label: action.label, run: () => { m.fin = undefined; void Promise.resolve().then(action.run).catch((e) => notify.error(e, `« ${action.label} » n’a pas marché`)) } },
      onclose: () => {
        if (m.id === null) return
        m.id = null
        messages = messages.filter((x) => x !== m)
        finir(m)
        afficher()
      },
    })
  }
}

const terminer = () => { for (const m of messages.filter((x) => x.fin)) oublier(m) }
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', terminer)
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') terminer() })
}

function montrer(genre: Genre, texte: string, { panne = false, action, fin }: { panne?: boolean; action?: ActionMessage; fin?: () => void } = {}) {
  const pareil = messages.find((m) => (panne ? m.panne : m.genre === genre && m.texte === texte && !m.action && !action))
  if (pareil) oublier(pareil)
  messages.push({ genre, texte, nombre: pareil && !panne ? pareil.nombre + 1 : 1, panne, action, fin, id: null })
  afficher()
}

export const estPanne = (e: unknown) => (e instanceof ApiError ? e.status === 0 || e.status >= 500 : e instanceof TypeError)

export const notify = {
  ok: (m: string, action?: ActionMessage) => montrer('succes', m, { action }),
  info: (m: string, action?: ActionMessage) => montrer('info', m, { action }),
  annulable: (m: string, annuler: () => unknown, fin?: () => void) => montrer('succes', m, { action: { label: 'Annuler', run: annuler }, fin }),
  error: (e: unknown, fallback = 'Une erreur est survenue') => {
    debug.log('error', 'interface', `${fallback} — ${e instanceof ApiError ? `${e.status} ${e.code} : ${e.message}` : String(e)}`)
    const panne = estPanne(e)
    montrer('erreur', panne ? `${fallback.replace(/[.\s]+$/, '')}. Réessaie dans un moment.` : messageOf(e, fallback), { panne })
  },
  /** Message d'erreur déjà rédigé. */
  fail: (message: string, action?: ActionMessage) => montrer('erreur', message, { action }),
}

/** Message lisible pour l'utilisateur à partir d'une erreur de l'API. */
export function messageOf(e: unknown, fallback = 'Une erreur est survenue'): string {
  if (e instanceof ApiError) {
    if (e.status === 429 && e.code !== 'slowmode') return 'Trop de demandes, patiente quelques secondes.'
    if (e.status === 413) return e.code.startsWith('http_') || !e.message ? 'Fichier trop gros.' : e.message
    if (e.status === 0 || e.status >= 500) return fallback
    return e.message || fallback
  }
  if (e instanceof TypeError) return 'Connexion au serveur impossible.'
  return fallback
}
