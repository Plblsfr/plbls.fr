import type { IconName } from '@plbls/ui-svelte'
import { SERVICES_A_DEMANDER, estServiceADemander } from './arrivee'
import { api, entracteApi } from './api'
import { hrefs } from './route.svelte'
import { app } from './store.svelte'
import type { DemandeAcces, Report } from './types'
import type { EntracteRequest } from '../sections/entracte/entracte'
import { problems, regieApi } from '../sections/regie/regie'
import { vigieApi, type Surveillance } from '../sections/vigie/api'

const RELECTURE = 45_000

export interface ATraiterLigne { cle: string; icone: IconName; texte: string; detail: string; href: string; date?: string }
export interface Attentes { films: EntracteRequest[]; problemes: number; signalements: Report[]; pannes: Surveillance[]; demandes: DemandeAcces[] }

export const phraseDemande = (d: Pick<DemandeAcces, 'name' | 'service'>) =>
  estServiceADemander(d.service) ? `${d.name} demande l'accès à ${SERVICES_A_DEMANDER[d.service]}` : `${d.name} ne peut pas entrer`

export function lignesATraiter(a: Attentes): ATraiterLigne[] {
  const films = a.films.length
  return [
    ...a.demandes.map((d) => ({ cle: `d${d.id}`, icone: 'cadenas' as IconName, texte: phraseDemande(d), detail: 'Attend ta réponse', href: hrefs.admin('acces', '', `compte=${encodeURIComponent(d.sub)}`), date: d.created_at })),
    ...a.pannes.map((m) => ({ cle: `v${m.id}`, icone: 'alerte' as IconName, texte: `${m.name} ne répond plus`, detail: 'Surveillances', href: hrefs.admin('vigie', '', `surveillance=${m.id}`), date: m.since ?? undefined })),
    ...a.signalements.map((r) => ({ cle: `s${r.id}`, icone: 'flag' as IconName, texte: `Signalement de ${r.author ?? 'quelqu\'un'}`, detail: r.title, href: hrefs.admin('reports', '', `signalement=${r.id}`), date: r.created_at })),
    ...(films ? [{ cle: 'films', icone: 'entracte' as IconName, texte: films > 1 ? `${films} films ou séries demandés` : `« ${a.films[0].title} » demandé`, detail: 'À accepter dans Entracte', href: hrefs.films('admin') }] : []),
    ...(a.problemes ? [{ cle: 'regie', icone: 'regie' as IconName, texte: a.problemes > 1 ? `Régie a ${a.problemes} problèmes` : 'Régie a un problème', detail: 'Téléchargements et disques', href: hrefs.regie() }] : []),
  ]
}

class ATraiter {
  attentes = $state.raw<Attentes>({ films: [], problemes: 0, signalements: [], pannes: [], demandes: [] })
  lu = $state(false)
  echec = $state('')
  lignes = $derived(lignesATraiter(this.attentes))
  films = $derived(app.movies && app.entracteMe?.permissions.admin ? this.attentes.films.length : 0)
  regie = $derived(this.attentes.problemes)
  administration = $derived(this.attentes.demandes.length + this.attentes.pannes.length + this.attentes.signalements.length)
  private tour = 0

  relire = async () => {
    const tour = ++this.tour
    const avant = this.attentes
    const section = (id: string) => app.adminSections.some((s) => s.id === id)
    let manque = false
    const lire = <T>(permis: boolean, appel: () => Promise<T>, vide: T, garde: T) => (permis ? appel().catch(() => { manque = true; return garde }) : Promise.resolve(vide))
    const [films, problemes, signalements, pannes, demandes] = await Promise.all([
      lire(app.movies && !!app.entracteMe?.permissions.admin, async () => (await entracteApi.adminRequests({ state: 'en_attente' })).items, [], avant.films),
      lire(app.regie, async () => problems(await regieApi.status()), 0, avant.problemes),
      lire(section('reports'), () => api.adminReports({ status: 'new' }), [], avant.signalements),
      lire(app.vigie, async () => (await vigieApi.lister()).filter((m) => m.state === 'down'), [], avant.pannes),
      lire(section('acces'), () => api.accessRequests(), [], avant.demandes),
    ])
    if (tour !== this.tour) return
    this.attentes = { films, problemes, signalements, pannes, demandes }
    this.echec = manque ? 'Impossible de lire tout ce qui attend pour le moment.' : ''
    this.lu = true
  }

  suivre = () => {
    const visible = () => { if (document.visibilityState === 'visible') void this.relire() }
    const t = setInterval(visible, RELECTURE)
    document.addEventListener('visibilitychange', visible)
    return () => { clearInterval(t); document.removeEventListener('visibilitychange', visible) }
  }
}

export const aTraiter = new ATraiter()
