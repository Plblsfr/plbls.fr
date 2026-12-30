import { fireEvent, render, waitFor, within } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from 'vitest'
import Entete from '../../socle/components/Entete.svelte'
import { ApiError } from '../../socle/http'
import { filmsApi } from '../entracte/api'
import '../../plbls/src/services'
import { app } from '../estompe/lib/store.svelte'
import type { FilmDetail } from '../entracte/films'
import { partage } from './essais'
import SablierPartage from './SablierPartage.svelte'
import SablierProfil from './SablierProfil.svelte'
import { sablierApi, type ChoixPartage, type Partage, type Profil } from './sablier'
import { sablier } from './sablier.svelte'

vi.mock('../entracte/api', async (orig) => ({ ...(await orig<typeof import('../entracte/api')>()), entracteOn: () => true }))

beforeEach(() => { sablier.reinitialiser() })
afterEach(() => { vi.restoreAllMocks(); sablier.reinitialiser(); app.meId = '' })

function serveur() {
  const etat: Partage = partage()
  const VALEURS: Record<string, { unit: 'count' | 'seconds'; mois: number; total: number }> = { 'messaging.messages': { unit: 'count', mois: 642, total: 8640 }, 'usage.active_seconds': { unit: 'seconds', mois: 112_800, total: 1_483_200 }, 'entracte.movies_watched': { unit: 'count', mois: 4, total: 38 } }
  const profil = (): Profil => {
    const stats = etat.stats.filter((s) => s.shared)
    return {
      month: stats.map((s) => ({ key: s.key, label: s.label, domain: s.domain, unit: VALEURS[s.key].unit, value: VALEURS[s.key].mois })),
      total: stats.map((s) => ({ key: s.key, label: s.label, domain: s.domain, unit: VALEURS[s.key].unit, value: VALEURS[s.key].total })),
      trophies: etat.trophies.filter((t) => t.shared).map((t) => ({ name: t.name, description: '', icon: t.icon, tier: 2, unlocked_at: '2026-11-14' })),
    }
  }
  const partager = vi.spyOn(sablierApi, 'partager').mockImplementation(async (choix: ChoixPartage) => {
    for (const s of etat.stats) if (choix.stats && s.key in choix.stats) s.shared = choix.stats[s.key]
    for (const t of etat.trophies) if (choix.trophies && String(t.id) in choix.trophies) t.shared = choix.trophies[String(t.id)]
    return structuredClone(etat)
  })
  vi.spyOn(sablierApi, 'partage').mockImplementation(async () => structuredClone(etat))
  const lireProfil = vi.spyOn(sablierApi, 'profil').mockImplementation(async () => profil())
  return { partager, lireProfil }
}
const bloc = (vue: { container: HTMLElement }) => vue.container.querySelector('[data-bloc="stats-profil"]')

async function monter() {
  app.meId = 'u-moi'
  render(Entete)
  const vue = render(SablierPartage)
  await fireEvent.click(await vue.findByRole('button', { name: 'Ajouter une stat' }))
  const fenetre = await waitFor(() => { const f = document.querySelector<HTMLElement>('plbls-modal'); expect(f).not.toBeNull(); return f! })
  expect(fenetre.getAttribute('title')).toBe('Ce que les autres voient')
  return { vue, choix: within(fenetre) }
}

describe('partage sur le profil', () => {
  it('C6 : rien n’est public par défaut, et le profil n’a alors pas de bloc', async () => {
    const { lireProfil } = serveur()
    const { vue, choix } = await monter()
    const puces = choix.getAllByRole('button', { pressed: false })
    expect(puces.map((p) => p.textContent?.trim())).toEqual(['Temps actif', 'Messages envoyés', 'Films vus', 'Encore un épisode'])
    expect(choix.queryAllByRole('button', { pressed: true })).toEqual([])
    expect(choix.getByText('Vu seulement par qui a aussi accès à Entracte.')).toBeInTheDocument()
    await waitFor(() => expect(lireProfil).toHaveBeenCalledWith('u-moi'))
    expect(await vue.findByText(/les autres ne voient aucune de tes stats/)).toBeInTheDocument()
    expect(bloc(vue)).toBeNull()
  })

  it('C6 : une stat choisie part en PUT et paraît aussitôt dans l’aperçu, puis disparaît touchée de nouveau', async () => {
    const { partager } = serveur()
    const { vue, choix } = await monter()
    await fireEvent.click(choix.getByRole('button', { name: 'Messages envoyés' }))
    await waitFor(() => expect(partager).toHaveBeenCalledWith({ stats: { 'messaging.messages': true } }))
    await waitFor(() => expect(bloc(vue)).not.toBeNull())
    expect(bloc(vue)!.textContent).toContain('Messages envoyés')
    expect(bloc(vue)!.textContent).toContain('642')
    expect(bloc(vue)!.textContent).not.toContain('Temps actif')
    await fireEvent.click(vue.getByRole('button', { name: 'Total' }))
    expect(bloc(vue)!.textContent).toContain('8 640')
    expect(vue.queryByRole('button', { name: 'Régler ce que j’affiche' })).toBeNull()
    await fireEvent.click(choix.getByRole('button', { name: 'Messages envoyés', pressed: true }))
    await waitFor(() => expect(partager).toHaveBeenLastCalledWith({ stats: { 'messaging.messages': false } }))
    await waitFor(() => expect(bloc(vue)).toBeNull())
  })

  it('C6 : un trophée se choisit sur sa médaille et paraît sur le profil', async () => {
    const { partager } = serveur()
    const { vue, choix } = await monter()
    await fireEvent.click(choix.getByRole('button', { name: 'Encore un épisode' }))
    await waitFor(() => expect(partager).toHaveBeenCalledWith({ trophies: { 2: true } }))
    await waitFor(() => expect(bloc(vue)).not.toBeNull())
    expect(bloc(vue)!.textContent).toContain('Palier 2 · 14 nov. 2026')
    const profil = render(SablierProfil, { id: 'u-moi', mien: true, onregler: () => {} })
    expect(await profil.findByRole('button', { name: 'Régler ce que j’affiche' })).toBeInTheDocument()
  })

  it('un refus du serveur remet le choix et le dit', async () => {
    serveur()
    vi.spyOn(sablierApi, 'partager').mockRejectedValue(new ApiError(400, 'invalid', 'stat non partageable'))
    const { choix } = await monter()
    const puce = choix.getByRole('button', { name: 'Temps actif' })
    await fireEvent.click(puce)
    await waitFor(() => expect(puce.getAttribute('aria-pressed')).toBe('false'))
  })

  it('le bloc du profil reste absent si Sablier échoue', async () => {
    const lire = vi.spyOn(sablierApi, 'profil').mockRejectedValue(new TypeError('Failed to fetch'))
    const profil = render(SablierProfil, { id: 'u-autre' })
    await waitFor(() => expect(lire.mock.results[0]?.type).toBe('return'))
    await expect(lire.mock.results[0].value).rejects.toBeInstanceOf(TypeError)
    expect(bloc(profil)).toBeNull()
  })

  it('profil d’une autre personne : stats et trophées servis, libellés du domaine', async () => {
    vi.spyOn(sablierApi, 'profil').mockResolvedValue({ month: [], total: [{ key: 'entracte.movies_watched', label: 'Films vus', domain: 'entracte', unit: 'count', value: 38 }], first_day: '2024-03-03', trophies: [{ name: 'Signature', description: '', icon: 'icone-inconnue', tier: 1, unlocked_at: '2026-10-02' }] })
    const profil = render(SablierProfil, { id: 'u-camille' })
    await waitFor(() => expect(bloc(profil)).not.toBeNull())
    expect(bloc(profil)!.textContent).toContain('Films vus · Entracte')
    expect(bloc(profil)!.textContent).toContain('Depuis le 3 mars 2024.')
    expect(bloc(profil)!.textContent).toContain('Signature')
    expect(profil.queryByRole('group', { name: 'Période des stats' })).toBeNull()
  })

  it('un badge d’Entracte rendu public part en PUT et s’affiche sur le profil avec le titre lu dans Entracte', async () => {
    const base = filmsApi.base
    filmsApi.base = 'https://entracte.test'
    onTestFinished(() => { filmsApi.base = base })
    vi.spyOn(filmsApi, 'item').mockImplementation(async (id: string) => ({ id, title: id === 'f1' ? 'Le Grand Film' : 'La Série', poster: false }) as FilmDetail)
    const badges = [
      { key: 'season:s1:2', kind: 'season' as const, title_id: 's1', season: 2, obtained_at: '2026-03-02T20:00:00Z', shared: false },
      { key: 'movie:f1', kind: 'movie' as const, title_id: 'f1', season: null, obtained_at: '2026-03-01T20:00:00Z', shared: false },
    ]
    const etat: Partage = { ...partage(), badges }
    const partager = vi.spyOn(sablierApi, 'partager').mockImplementation(async (choix: ChoixPartage) => {
      for (const b of badges) if (choix.badges && b.key in choix.badges) b.shared = choix.badges[b.key]
      return structuredClone(etat)
    })
    vi.spyOn(sablierApi, 'partage').mockImplementation(async () => structuredClone(etat))
    vi.spyOn(sablierApi, 'profil').mockImplementation(async () => ({ month: [], total: [], trophies: [], badges: badges.filter((b) => b.shared).map(({ shared: _s, ...b }) => b) }))
    const { vue, choix } = await monter()
    await waitFor(() => expect(choix.getAllByText('Le Grand Film').length).toBeGreaterThan(0))
    const reglages = choix.getAllByRole('switch', { name: 'Afficher sur mon profil' })
    expect(reglages).toHaveLength(2)
    await fireEvent.click(reglages[1])
    await waitFor(() => expect(partager).toHaveBeenCalledWith({ badges: { 'movie:f1': true } }))
    await waitFor(() => expect(bloc(vue)).not.toBeNull())
    expect(bloc(vue)!.textContent).toContain('Badges d’Entracte')
    await waitFor(() => expect(bloc(vue)!.textContent).toContain('Le Grand Film'))
    expect(bloc(vue)!.textContent).toContain('Film terminé · 1 mars 2026')
    expect(bloc(vue)!.textContent).not.toContain('Saison 2')
  })
})
