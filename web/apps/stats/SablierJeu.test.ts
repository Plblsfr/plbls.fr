import { fireEvent, render, waitFor, within } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import Entete from '../../socle/components/Entete.svelte'
import { router } from '../../socle/lib/route.svelte'
import '../../plbls/src/services'
import { app } from '../estompe/lib/store.svelte'
import { AUJOURDHUI, entracte, fauxClient, messagerie, statsPleines, statsVides, usage } from './essais'
import SablierJeu from './SablierJeu.svelte'
import ServiceNav from '../../socle/components/ServiceNav.svelte'
import { ongletsService } from '../../plbls/src/lib/ongletsservice'
import SablierSpace from './SablierSpace.svelte'
import { sablierApi, type ClientSablier } from './sablier'
import { sablier } from './sablier.svelte'

function brancher(over: Partial<ClientSablier> = {}) {
  const client = fauxClient(over)
  for (const cle of Object.keys(client) as (keyof ClientSablier)[]) vi.spyOn(sablierApi, cle).mockImplementation(client[cle] as never)
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(`${AUJOURDHUI}T10:00:00`))
  sablier.reinitialiser()
  app.details = { s1: { server: { id: 's1', name: 'Amis', owner_id: 'me', icon_version: 0 }, channels: [{ id: 'c1', name: 'général', kind: 'text', position: 0 }, { id: 'v1', name: 'Canapé', kind: 'voice', position: 1 }], members: [] } }
})
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); sablier.reinitialiser(); app.details = {}; sablier.moi = null; history.replaceState(null, '', '#/') })

const sansAnnonce = () => ({ unlocked: [], in_progress: [], hidden_remaining: 0 })

describe('SablierJeu', () => {
  const toutVu = async () => ({ ...(await fauxClient().trophees()), unlocked: (await fauxClient().trophees()).unlocked.map((t) => ({ ...t, seen: true })) })

  it('C1 : la page s’ouvre sur les chiffres de la semaine, puis les jours d’affilée, l’année et les trophées les plus proches', async () => {
    brancher({ trophees: async () => toutVu() })
    const vue = render(SablierSpace)
    expect(vue.getAllByRole('heading', { level: 1 })).toHaveLength(1)
    expect(await vue.findByRole('heading', { level: 2, name: 'Ta semaine' })).toBeInTheDocument()
    expect(vue.getAllByRole('region').map((r) => r.getAttribute('aria-label'))).toEqual(['Stats par domaine', 'Jours d’affilée', 'Activité des douze derniers mois', 'Presque là'])
    const proches = within(vue.getByRole('region', { name: 'Presque là' }))
    expect(proches.getByText('Vers l’argent · 76 %')).toBeInTheDocument()
    expect(proches.getByText('38 / 50')).toBeInTheDocument()
    expect(proches.queryByRole('progressbar')).toBeNull()
    expect(proches.getByRole('link', { name: 'Voir tous mes trophées' })).toHaveAttribute('href', '#/stats/trophees')
    const serie = within(vue.getByRole('region', { name: 'Jours d’affilée' }))
    expect(serie.getByText('Jours d’affilée, toutes activités')).toBeInTheDocument()
    expect(serie.getByText(/^Record : 41 jours\./)).toBeInTheDocument()
    expect(serie.getByText('Messagerie · 5 jours')).toBeInTheDocument()
    expect(serie.queryByText(/Entracte/)).toBeNull()
    expect(serie.getByRole('img', { name: 'Du 26 oct. au 18 nov. : 2 jours actifs sur 24' })).toBeInTheDocument()
    const annee = within(vue.getByRole('region', { name: 'Activité des douze derniers mois' }))
    const grille = annee.getByRole('slider', { name: '2 jours actifs du 17 nov. 2025 au 18 nov. 2026, une case par jour, une colonne par semaine' })
    expect(vue.container.querySelectorAll('.sab-chaleur-grille i')).toHaveLength(371)
    expect(annee.getByText('Touche un jour pour voir sa durée.')).toBeInTheDocument()
    await fireEvent.keyDown(grille, { key: 'ArrowLeft' })
    await fireEvent.keyDown(grille, { key: 'ArrowLeft' })
    expect(annee.getByText('mercredi 11 novembre, pas d’activité')).toBeInTheDocument()
    expect(vue.getByRole('button', { name: 'Semaine', pressed: true })).toBeInTheDocument()
    expect(vue.getByRole('button', { name: 'Semaine suivante' })).toBeDisabled()
    expect(vue.getByRole('button', { name: 'Semaine précédente' })).toBeEnabled()
  })

  it('tant que les chiffres de la période choisie ne sont pas lus, aucun chiffre de l’ancienne ne reste', async () => {
    let panne = false
    const s = statsPleines()
    brancher({ trophees: async () => sansAnnonce(), usage: async (p) => { if (panne && p === 'month') throw new TypeError('Failed to fetch'); return s.usage } })
    const vue = render(SablierJeu)
    expect(await vue.findByText('31 h 20')).toBeInTheDocument()
    panne = true
    await fireEvent.click(vue.getByRole('button', { name: 'Mois' }))
    expect(vue.queryByText('31 h 20')).toBeNull()
    expect(await vue.findByRole('alert')).toHaveTextContent('Les stats ne répondent pas. Rien n’est perdu.')
    expect(vue.queryByText('31 h 20')).toBeNull()
    panne = false
    await fireEvent.click(vue.getByRole('button', { name: 'Réessayer' }))
    expect(await vue.findByText('31 h 20')).toBeInTheDocument()
  })

  it('les trophées ont leur page : débloqués d’abord, cherchés par leur nom, marqués vus', async () => {
    const marquer = vi.fn(async () => {})
    brancher({ marquerVus: marquer })
    render(Entete)
    const vue = render(SablierSpace, { section: 'trophees' })
    const tro = within(await vue.findByRole('region', { name: 'Trophées' }))
    await waitFor(() => expect(marquer).toHaveBeenCalledWith({ trophies: [2] }))
    expect(document.querySelector('[data-annonce]')).toBeNull()
    expect(tro.getByText('3 débloqués sur 8')).toBeInTheDocument()
    expect(tro.getByRole('button', { name: 'Débloqués', pressed: true })).toBeInTheDocument()
    expect(tro.getByText('Débloqué le 3 sept.')).toBeInTheDocument()
    expect(tro.queryByText('Cinéphile')).toBeNull()
    expect(within(tro.getByRole('list', { name: 'Médailles par matière' })).getAllByRole('listitem').map((li) => li.textContent)).toEqual(['Bronze · 1', 'Argent · 1', 'Or · 0', 'Exploits · 2'])
    await fireEvent.click(tro.getByRole('button', { name: 'Tous' }))
    expect(await tro.findByRole('progressbar', { name: 'Cinéphile, palier 2' })).toHaveAttribute('aria-valuenow', '76')
    expect(tro.getByText('4 trophées cachés')).toBeInTheDocument()
    await fireEvent.input(vue.getAllByRole('searchbox', { name: 'Chercher un trophée' })[0], { target: { value: 'cine' } })
    await waitFor(() => expect(tro.getAllByRole('listitem')).toHaveLength(1))
    expect(tro.getByText('Cinéphile')).toBeInTheDocument()
  })

  it('plusieurs trophées à annoncer : une seule fenêtre, et la fermer les marque tous vus', async () => {
    const marquer = vi.fn(async () => {})
    brancher({ marquerVus: marquer, trophees: async () => ({ ...(await fauxClient().trophees()), unlocked: (await fauxClient().trophees()).unlocked.map((t) => ({ ...t, seen: false })) }) })
    render(SablierJeu)
    const annonce = await waitFor(() => { const a = document.querySelector<HTMLElement>('[data-annonce="trophees"]'); expect(a).not.toBeNull(); return a! })
    expect(annonce.closest('plbls-modal')?.getAttribute('title')).toBe('3 trophées débloqués')
    expect(within(annonce).getAllByRole('listitem').map((li) => li.textContent?.trim())).toEqual(['Encore un épisode', 'Premier jour', 'Signature'])
    await fireEvent.click(within(annonce).getByRole('button', { name: 'Voir ma collection' }))
    await waitFor(() => expect(marquer).toHaveBeenCalledWith({ trophies: [2, 21, 28] }))
    expect(marquer).toHaveBeenCalledTimes(1)
    expect(router.current).toMatchObject({ name: 'service', service: 'stats', section: 'trophees' })
    expect(document.querySelector('[data-annonce]')).toBeNull()
  })

  it('C2 : une stat nulle n’est pas rendue, un domaine sans accès n’a que sa carte courte', async () => {
    const s = statsPleines()
    brancher({ trophees: async () => sansAnnonce(), entracte: async () => s.entracte })
    const vue = render(SablierJeu)
    const domaines = within(await vue.findByRole('region', { name: 'Stats par domaine' }))
    expect(domaines.getByText('Plus longue session')).toBeInTheDocument()
    expect(domaines.queryByText('Intros passées')).toBeNull()
    expect(domaines.getByText('salon supprimé')).toBeInTheDocument()
    expect(domaines.getByText('# général')).toBeInTheDocument()
  })

  it('C2 : un domaine sans donnée a une carte courte qui renvoie vers une période qui en a', async () => {
    const pleines = statsPleines()
    const lu: string[] = []
    brancher({
      trophees: async () => sansAnnonce(),
      usage: async (p) => { lu.push(p); return pleines.usage },
      entracte: async (p) => (p === 'week' ? entracte() : pleines.entracte),
    })
    const vue = render(SablierJeu)
    await vue.findByRole('region', { name: 'Stats par domaine' })
    await fireEvent.click(vue.getByRole('button', { name: 'Semaine' }))
    const carte = await waitFor(() => { const c = vue.container.querySelector('[data-domaine="entracte"][data-etat="vide"]'); expect(c).not.toBeNull(); return c as HTMLElement })
    expect(carte.textContent).toContain('Rien regardé cette semaine')
    await fireEvent.click(await within(carte).findByRole('button', { name: 'Voir novembre' }))
    await vue.findByRole('heading', { level: 2, name: 'Ton mois de novembre' })
    await waitFor(() => expect(vue.container.querySelector('[data-domaine="entracte"][data-etat="pleine"]')).not.toBeNull())
  })

  it('C3 : changer de période et naviguer rechargent les trois domaines', async () => {
    const lus: string[] = []
    const s = statsPleines()
    brancher({
      trophees: async () => sansAnnonce(),
      usage: async (p, d) => { lus.push(`usage ${p} ${d}`); return s.usage },
      entracte: async (p, d) => { lus.push(`entracte ${p} ${d}`); return s.entracte },
      messagerie: async (p, d) => { lus.push(`messaging ${p} ${d}`); return s.messaging },
    })
    const vue = render(SablierJeu)
    await vue.findByRole('region', { name: 'Stats par domaine' })
    lus.length = 0
    await fireEvent.click(vue.getByRole('button', { name: 'Année' }))
    await waitFor(() => expect(lus).toHaveLength(3))
    expect(lus.map((l) => l.split(' ')[0]).sort()).toEqual(['entracte', 'messaging', 'usage'])
    expect(new Set(lus.map((l) => l.slice(l.indexOf(' ') + 1)))).toEqual(new Set(['year 2026-11-18']))
    expect(await vue.findByRole('heading', { level: 2, name: 'Ton année 2026' })).toBeInTheDocument()
    expect(vue.getByRole('button', { name: 'Année précédente' })).toBeDisabled()
    expect(vue.getByRole('button', { name: 'Année suivante' })).toBeDisabled()
    await fireEvent.click(vue.getByRole('button', { name: 'Mois' }))
    await fireEvent.click(await vue.findByRole('button', { name: 'Mois précédent' }))
    await fireEvent.click(vue.getByRole('button', { name: 'Mois précédent' }))
    expect(await vue.findByText('Septembre 2026')).toBeInTheDocument()
    expect(vue.getByRole('button', { name: 'Mois précédent' })).toBeDisabled()
    expect(lus.at(-1)).toMatch(/ month 2026-09-30$/)
    await fireEvent.click(vue.getByRole('button', { name: 'Tout' }))
    await waitFor(() => expect(vue.queryByRole('button', { name: 'Mois précédent' })).toBeNull())
  })

  it('personne sans activité : un état vide, aucune carte à zéro', async () => {
    const v = statsVides(null)
    brancher({ usage: async () => v.usage, entracte: async () => v.entracte, messagerie: async () => v.messaging, trophees: async () => ({ unlocked: [], in_progress: [{ id: 21, key: 'premier_jour', name: 'Premier jour', description: '', icon: 'etoile', tier: 0, tiers: 1, value: 0, next_threshold: 1, unit: 'count' }], hidden_remaining: 2 }), series: async () => ({ global: { current: 0, best: 0 }, entracte: null, messaging: { current: 0, best: 0 } }) })
    const vue = render(SablierJeu)
    expect(await vue.findByText('Rien à raconter pour l’instant')).toBeInTheDocument()
    expect(vue.getByText('3 trophées à débloquer')).toBeInTheDocument()
    expect(vue.queryByRole('region', { name: 'Stats par domaine' })).toBeNull()
  })

  it('série arrêtée et activité illisible : le record seul, ni calendrier ni grille', async () => {
    brancher({ trophees: async () => sansAnnonce(), series: async () => ({ global: { current: 0, best: 9 }, entracte: null, messaging: { current: 0, best: 9 } }), usage: async (p) => { if (p === 'year') throw new TypeError('Failed to fetch'); return statsPleines().usage } })
    const vue = render(SablierJeu)
    const serie = within(await vue.findByRole('region', { name: 'Jours d’affilée' }))
    expect(serie.getByText('Aucun pour le moment')).toBeInTheDocument()
    expect(serie.getByText(/^Record : 9 jours\./)).toBeInTheDocument()
    expect(serie.queryByRole('img')).toBeNull()
    expect(vue.queryByRole('region', { name: 'Activité des douze derniers mois' })).toBeNull()
    expect(vue.queryByRole('region', { name: 'Trophées' })).toBeNull()
  })

  it('Sablier injoignable : état d’erreur avec « Réessayer »', async () => {
    let panne = true
    brancher({ trophees: async () => { if (panne) throw new TypeError('Failed to fetch'); return sansAnnonce() } })
    const vue = render(SablierJeu)
    expect(await vue.findByRole('alert')).toHaveTextContent('Les stats ne répondent pas. Rien n’est perdu.')
    panne = false
    await fireEvent.click(vue.getByRole('button', { name: 'Réessayer' }))
    expect(await vue.findByRole('region', { name: 'Stats par domaine' })).toBeInTheDocument()
  })

  it('C5 : l’annonce d’un trophée non vu le marque vu, propose de l’afficher, puis la pastille s’éteint', async () => {
    const vus = new Set<number>()
    const partager = vi.fn(async () => ({ stats: [], trophies: [{ id: 2, name: 'Encore un épisode', icon: 'tele', shared: true }] }))
    const marquer = vi.fn(async (v: { trophies?: number[] | 'all' }) => { if (Array.isArray(v.trophies)) for (const id of v.trophies) vus.add(id) })
    brancher({ nonVus: async () => ({ trophies: vus.has(2) ? 0 : 1, recaps: 0 }), marquerVus: marquer, partager, recaps: async () => [] })
    await sablier.chargerNonVus()
    const nav = render(ServiceNav, { service: ongletsService({ name: 'service', service: 'stats' })! })
    expect(nav.getByRole('img', { name: 'Nouveau trophée' })).toBeInTheDocument()
    const vue = render(SablierJeu)
    const annonce = await waitFor(() => { const a = vue.container.ownerDocument.querySelector('[data-annonce="trophee"]'); expect(a).not.toBeNull(); return a as HTMLElement })
    expect(annonce.textContent).toContain('Encore un épisode')
    expect(annonce.textContent).toContain('Privé tant que tu ne l’affiches pas sur ton profil.')
    expect(annonce.textContent).toContain('Prochain palier à 1 000.')
    await fireEvent.click(within(annonce).getByRole('button', { name: 'L’afficher sur mon profil' }))
    await waitFor(() => expect(partager).toHaveBeenCalledWith({ trophies: { 2: true } }))
    await waitFor(() => expect(annonce.textContent).toContain('Affiché sur ton profil.'))
    await fireEvent.click(within(annonce).getByRole('button', { name: 'Fermer' }))
    await waitFor(() => expect(marquer).toHaveBeenCalledWith({ trophies: [2] }))
    await waitFor(() => expect(ongletsService({ name: 'service', service: 'stats' })!.liens.some((l) => l.nouveau)).toBe(false))
    expect(vue.container.ownerDocument.querySelector('[data-annonce="trophee"]')).toBeNull()
  })

  it('navigation : « Administration » seulement avec sablier:admin', () => {
    sablier.moi = { sub: 'kc-moi', name: 'moi', email: '', permissions: { access: true, admin: false }, sections: ['stats'] }
    const sans = render(ServiceNav, { service: ongletsService({ name: 'service', service: 'stats' })! })
    expect(sans.getAllByRole('link').map((a) => a.textContent?.trim())).toEqual(['Mes stats', 'Trophées', 'Récaps', 'Partage et données'])
    sans.unmount()
    sablier.moi = { sub: 'kc-moi', name: 'moi', email: '', permissions: { access: true, admin: true }, sections: ['stats', 'admin'] }
    const avec = render(ServiceNav, { service: ongletsService({ name: 'service', service: 'stats' })! })
    expect(avec.getByRole('link', { name: 'Administration' })).toHaveAttribute('href', '#/stats/admin')
  })

  it('utilisation seule, sans message : pas de ligne de messagerie à zéro', async () => {
    brancher({ trophees: async () => sansAnnonce(), usage: async () => usage({ seconds: 600, active_days: 1, by_day: [{ day: AUJOURDHUI, seconds: 600 }] }), entracte: async () => entracte(), messagerie: async () => messagerie() })
    const vue = render(SablierJeu)
    await vue.findByRole('region', { name: 'Stats par domaine' })
    expect(vue.container.querySelector('[data-domaine="messaging"]')?.getAttribute('data-etat')).toBe('vide')
    expect(vue.queryByText('Réactions')).toBeNull()
    expect(vue.queryByText('0')).toBeNull()
  })
})
