import { pluriel } from '@plbls/ui-svelte'
import type { Anomalie, Filtres, Ligne } from './api'

const NOMS: Record<string, string> = { regie: 'Régie' }
export const nomService = (source: string) => NOMS[source] ?? source.charAt(0).toUpperCase() + source.slice(1)

export const quand = (date: string | number) => new Date(date).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', second: '2-digit' })

export function phrase(a: Anomalie): { titre: string; detail: string; filtres: Filtres } {
  switch (a.rule) {
    case 'crash':
      return { titre: `${nomService(a.subject)} a planté`, detail: `${pluriel(a.count, 'plantage')} en 10 minutes`, filtres: { source: a.subject, level: 'ERROR' } }
    case 'errors':
      return { titre: `${nomService(a.subject)} répond par des erreurs`, detail: `Jusqu’à ${pluriel(a.count, 'erreur')} en 5 minutes`, filtres: { source: a.subject, level: 'ERROR' } }
    case 'refused':
      return { titre: `${a.subject} insiste malgré les refus`, detail: `Jusqu’à ${a.count} refus en 10 minutes`, filtres: { ip: a.subject } }
    case 'scan':
      return { titre: `${a.subject} cherche des pages au hasard`, detail: `Jusqu’à ${pluriel(a.count, 'page')} inconnues en 10 minutes`, filtres: { ip: a.subject } }
  }
}

export const titre = (anomalies: Anomalie[]) => {
  const n = anomalies.filter((a) => a.active).length
  return n ? `${pluriel(n, 'anomalie')} en cours` : 'Rien d’anormal'
}

export const resume = (l: Ligne) => (l.target === 'requete' ? `${l.method} ${l.path} ${l.status}` : l.message)
