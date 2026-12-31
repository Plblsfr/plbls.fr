import { pluriel, type IconName } from '@plbls/ui-svelte'
import { SUPPRESSION_COMPTE } from '$socle/lib/signalements'
import { messageOf } from '$socle/lib/ui'
import type { DemandeAcces, Report, ReportStatus } from '$apps/estompe/lib/types'
import { seasonsLabel, type EntracteRequest } from '$apps/entracte/entracte'
import type { Anomalie } from '../sections/sentinelle/api'
import type { Surveillance } from '../sections/vigie/api'
import { requestAt } from './api'
import { PLBLS } from './droits'
import { hrefs } from './route.svelte'

const RELECTURE = 45_000

export interface Attentes { total: number; missing: string[]; access: DemandeAcces[]; requests: EntracteRequest[]; reports: Report[]; monitors: Surveillance[]; alerts: Anomalie[] }
export interface LigneATraiter { cle: string; icone: IconName; ton: '' | 'rose' | 'att' | 'dgr'; texte: string; detail: string; action: string; href: string; demande?: DemandeAcces }

const RIEN: Attentes = { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] }
const ILLISIBLES: Record<string, string> = { access: 'les demandes d’accès', requests: 'les demandes d’Entracte', reports: 'les retours', monitors: 'les surveillances', alerts: 'la sécurité' }

export const SERVICES: Record<string, string> = { estompe: 'Plbls', entracte: 'Entracte', sablier: 'Stats', tirelire: 'Tirelire', pellicule: 'Pellicule', escale: 'Voyages' }

export const TONS_RETOUR: Record<ReportStatus, string> = { new: 'info', in_progress: 'att', resolved: 'ok', rejected: 'dgr', duplicate: '' }

export const phraseDemande = (d: Pick<DemandeAcces, 'name' | 'permission'>) =>
  d.permission === PLBLS ? `${d.name} voudrait entrer dans Plbls` : `${d.name} demande l'accès à ${SERVICES[d.permission.split(':')[0]] ?? d.permission}`

const le = (d: string) => new Date(d).toLocaleString('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })

export const lignesATraiter = (a: Attentes): LigneATraiter[] => [
  ...a.access.map((d) => ({ cle: `d${d.id}`, icone: 'cadenas' as const, ton: 'rose' as const, texte: phraseDemande(d), detail: `Demandé le ${le(d.created_at)}`, action: 'Voir', href: hrefs.personne(d.sub), demande: d })),
  ...a.alerts.map((x) => ({ cle: `a${x.id}`, icone: 'bouclier' as const, ton: 'dgr' as const, texte: x.title, detail: x.detail || `Depuis le ${le(x.since)}`, action: 'Regarder', href: hrefs.page('securite') })),
  ...a.monitors.map((m) => ({ cle: `m${m.id}`, icone: 'alerte' as const, ton: 'att' as const, texte: `${m.name} ne répond plus`, detail: m.since ? `Depuis le ${le(m.since)}` : 'Surveillances', action: 'Voir', href: hrefs.surveillances(String(m.id)) })),
  ...a.requests.map((r) => ({ cle: `e${r.id}`, icone: 'film' as const, ton: '' as const, texte: `${r.title}${r.year ? ` (${r.year})` : ''}`, detail: `${seasonsLabel(r)} · demande de ${r.requesters?.[0]?.name || 'quelqu’un'}`, action: 'Voir', href: hrefs.entracte('demandes') })),
  ...a.reports.map((r) => ({ cle: `r${r.id}`, icone: r.category === 'interface' ? ('pinceau' as const) : ('drapeau' as const), ton: '' as const, texte: r.title, detail: `${r.category === 'interface' ? 'Idée proposée' : r.category === SUPPRESSION_COMPTE ? 'Suppression de compte demandée' : 'Problème signalé'} par ${r.author ?? 'quelqu’un'}`, action: 'Lire', href: hrefs.retours(r.id) })),
]

export const phraseAccueil = (total: number) => (total ? `${pluriel(total, 'chose')} ${total > 1 ? 'attendent' : 'attend'} ta réponse` : 'Tout va bien')

class ATraiter {
  attentes = $state.raw<Attentes>(RIEN)
  lu = $state(false)
  erreur = $state('')
  lignes = $derived(lignesATraiter(this.attentes))
  illisibles = $derived(this.attentes.missing.map((m) => ILLISIBLES[m] ?? m))

  relire = async () => {
    try {
      this.attentes = await requestAt<Attentes>('', 'GET', '/api/attente')
      this.lu = true
      this.erreur = ''
    } catch (e) { this.erreur = messageOf(e, 'Impossible de lire ce qui attend.') }
  }

  suivre() {
    void this.relire()
    const visible = () => { if (document.visibilityState === 'visible') void this.relire() }
    const t = setInterval(visible, RELECTURE)
    document.addEventListener('visibilitychange', visible)
    return () => { clearInterval(t); document.removeEventListener('visibilitychange', visible) }
  }
}

export const aTraiter = new ATraiter()
