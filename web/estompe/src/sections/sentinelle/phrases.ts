import { pluriel } from '@plbls/ui-svelte'
import type { Anomalie, Filtres, Ligne } from './api'

const NOMS: Record<string, string> = { regie: 'Régie', vps: 'VPS' }
export const nomService = (source: string) => NOMS[source] ?? source.charAt(0).toUpperCase() + source.slice(1)

export const quand = (date: string | number) => new Date(date).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', second: '2-digit' })

const PAR_ADRESSE = ['refused', 'scan', 'password_ip', 'ssh']
const DU_SERVICE = ['crash', 'errors', 'silence']
const PAR_TYPE: Record<string, string> = { password: 'connexion', password_ip: 'connexion', new_ip: 'connexion', credential: 'connexion', vps: 'vps', ssh: 'vps' }

export const filtresDe = (a: Anomalie): Filtres => ({
  kind: PAR_TYPE[a.rule],
  source: DU_SERVICE.includes(a.rule) ? a.subject : undefined,
  level: a.rule === 'crash' || a.rule === 'errors' ? 'ERROR' : a.rule === 'vps' ? 'WARN' : undefined,
  ip: PAR_ADRESSE.includes(a.rule) ? a.subject : undefined,
  user: a.account ? a.subject : undefined,
})

export const moment = (a: Anomalie) => (a.once ? `Le ${quand(a.last)}` : a.active ? `En cours depuis le ${quand(a.since)}` : `Terminé, dernière fois le ${quand(a.last)}`)

export const titre = (anomalies: Anomalie[]) => {
  const n = anomalies.filter((a) => a.active && !a.once).length
  return n ? `${pluriel(n, 'anomalie')} en cours` : 'Rien d’anormal'
}

export const resume = (l: Ligne) => (l.target === 'requete' ? `${l.method} ${l.path} ${l.status}` : [l.message, l.details?.objet ?? l.details?.cible].filter(Boolean).join(' : '))
