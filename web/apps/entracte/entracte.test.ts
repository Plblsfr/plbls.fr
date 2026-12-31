import { fireEvent, render } from '@testing-library/svelte'
import { describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../socle/http'
import { entracteApi } from './api'
import { platform } from '../../socle/lib/platform'
import { entracte } from './entracte.svelte'
import RequestForm from './RequestForm.svelte'
import { sansDoublons, rubriqueActive, rubriques, requestSteps, freshNotifications, requestBody, requestableSeasons, seasonsLabel, sections, splitSearch, stateLabel, stateTone, type RequestableSeries, type SearchResult } from './entracte'

const serie = (seasons: Partial<RequestableSeries['seasons'][number]>[]): RequestableSeries => ({
  tmdb_id: 201, title: 'La Série', year: 2019, poster_url: null,
  seasons: seasons.map((s, i) => ({ number: i + 1, title: `Saison ${i + 1}`, episode_count: 8, available_count: 0, complete: false, request_state: null, ...s })),
})

describe('demandes', () => {
  it('libellés et tons des états', () => {
    expect(stateLabel('en_attente')).toBe('En attente')
    expect(stateLabel('refusee')).toBe('Refusée')
    expect(stateTone('disponible')).toBe('ok')
    expect(stateTone('refusee')).toBe('dgr')
    expect(stateTone('en_attente')).toBe('')
  })
  it('portée de la demande', () => {
    expect(seasonsLabel({ kind: 'movie', seasons: null })).toBe('Film')
    expect(seasonsLabel({ kind: 'series', seasons: null })).toBe('Série entière')
    expect(seasonsLabel({ kind: 'series', seasons: [2] })).toBe('Saison 2')
    expect(seasonsLabel({ kind: 'series', seasons: [1, 3] })).toBe('Saisons 1, 3')
  })
  it('saisons demandables : ni complètes ni déjà demandées', () => {
    const s = serie([{ complete: true, available_count: 8 }, {}, { request_state: 'en_attente' }])
    expect(requestableSeasons(s).map((x) => x.number)).toEqual([2])
  })
  it('corps : film, série entière, ou saisons précises (saison manquante d’une série présente)', () => {
    expect(requestBody('movie', 103, [])).toEqual({ kind: 'movie', tmdb_id: 103 })
    const absente = serie([{}, {}])
    expect(requestBody('series', 201, [1, 2], absente)).toEqual({ kind: 'series', tmdb_id: 201 })
    expect(requestBody('series', 201, [2], absente)).toEqual({ kind: 'series', tmdb_id: 201, seasons: [2] })
    const presente = serie([{ complete: true, available_count: 8 }, {}])
    expect(requestBody('series', 201, [2], presente)).toEqual({ kind: 'series', tmdb_id: 201, seasons: [2] })
    expect(requestBody('series', 201, [3, 2, 2], absente)).toEqual({ kind: 'series', tmdb_id: 201, seasons: [2, 3] })
  })
})

describe('recherche', () => {
  const r = (title: string, present: boolean): SearchResult => ({ id: present ? title : null, kind: 'movie', title, year: 2020, present, tmdb_id: title.length, requestable: !present })
  it('présents puis absents, distingués', () => {
    const { present, absent } = splitSearch([r('A', true), r('Absent', false), r('B', true)])
    expect(present.map((x) => x.title)).toEqual(['A', 'B'])
    expect(absent.map((x) => x.title)).toEqual(['Absent'])
  })
})

describe('notifications sans push (app Windows)', () => {
  it('ne montre que les nouvelles, dans l’ordre', () => {
    const n = (id: number) => ({ id, kind: 'disponible', request_id: null, title: `t${id}`, body: '', created_at: '' })
    expect(freshNotifications([n(5), n(3), n(4)], 3).map((x) => x.id)).toEqual([4, 5])
    expect(freshNotifications([n(1)], 1)).toEqual([])
  })
})

describe('sections de l’app', () => {
  const me = (access: boolean) => ({ sub: 's', name: 'n', email: '', permissions: { access, request: false, admin: false }, push: { web: false, fcm: false } })
  it('chacune selon sa permission', () => {
    expect(sections(true, null)).toEqual({ messagerie: true, entracte: false })
    expect(sections(false, me(true))).toEqual({ messagerie: false, entracte: true })
    expect(sections(true, me(true))).toEqual({ messagerie: true, entracte: true })
    expect(sections(false, me(false))).toEqual({ messagerie: false, entracte: false })
  })
})

describe('formulaire de demande', () => {
  it('le refus au-delà de la limite s’affiche et le formulaire reste ouvert', async () => {
    const message = 'Tu as déjà 20 demandes en attente. Attends une réponse avant d’en faire une autre.'
    vi.spyOn(entracteApi, 'request').mockRejectedValue(new ApiError(409, 'too_many_pending', message))
    const onclose = vi.fn()
    const vue = render(RequestForm, { kind: 'movie', tmdbId: 1, title: 'Film', onclose, ondone: vi.fn() })
    await fireEvent.click(vue.getByRole('button', { name: 'Envoyer la demande' }))
    expect((await vue.findByRole('alert')).textContent).toContain(message)
    expect(onclose).not.toHaveBeenCalled()
    vi.restoreAllMocks()
  })
  it('notifications coupées : après l’envoi, propose de les activer sur place, et dit quoi faire si l’appareil refuse', async () => {
    vi.spyOn(entracteApi, 'request').mockResolvedValue({ joined_existing: false } as Awaited<ReturnType<typeof entracteApi.request>>)
    vi.spyOn(entracte, 'enablePush').mockResolvedValue(false)
    const onclose = vi.fn()
    const vue = render(RequestForm, { kind: 'movie', tmdbId: 1, title: 'Film', onclose, ondone: vi.fn() })
    await fireEvent.click(vue.getByRole('button', { name: 'Envoyer la demande' }))
    await fireEvent.click(await vue.findByRole('button', { name: 'Oui, préviens-moi' }))
    expect(await vue.findByText('Tu suivras ta demande dans Mes demandes.')).toBeTruthy()
    expect(onclose).not.toHaveBeenCalled()
    vi.restoreAllMocks()
  })
})

describe('relevé des notifications', () => {
  it('une nouvelle demande mène à l’administration, le reste à mes demandes', async () => {
    localStorage.setItem('entracte.notifications.vues', '1')
    const n = (id: number, kind: string) => ({ id, kind, request_id: 'd', title: 't', body: 'b', created_at: '' })
    vi.spyOn(entracteApi, 'notifications').mockResolvedValue({ items: [n(3, 'acceptee'), n(2, 'nouvelle')], last_id: 3 })
    const montrer = vi.spyOn(platform.notifications, 'show').mockResolvedValue(undefined)
    await entracte.poll()
    expect(montrer.mock.calls.map(([x]) => x.href)).toEqual(['#/films/admin', '#/films/requests'])
    localStorage.removeItem('entracte.notifications.vues')
    vi.restoreAllMocks()
  })
  it('deux start() rapprochés ne laissent qu’un relevé périodique, et stop() pendant l’attente l’annule', async () => {
    vi.spyOn(entracteApi, 'notifications').mockResolvedValue({ items: [], last_id: 0 })
    const push = platform.notifications.push
    platform.notifications.push = null
    const actifs = new Set<unknown>()
    const pose = vi.spyOn(globalThis, 'setInterval').mockImplementation(((() => { const t = {}; actifs.add(t); return t }) as unknown) as typeof setInterval)
    const retire = vi.spyOn(globalThis, 'clearInterval').mockImplementation(((t: unknown) => { actifs.delete(t) }) as typeof clearInterval)
    await Promise.all([entracte.start(), entracte.start()])
    expect(actifs.size).toBe(1)
    const fin = entracte.start()
    entracte.stop()
    await fin
    expect(actifs.size).toBe(0)
    platform.notifications.push = push
    pose.mockRestore()
    retire.mockRestore()
    vi.restoreAllMocks()
  })
})

describe('rubriques', () => {
  const n = { movies: 12, series: 3 }
  it('quatre rubriques sans permission, « Mes demandes » selon les droits, rien de plus pour l’administration', () => {
    expect(rubriques(undefined, n).map((r) => r.label)).toEqual(['Accueil', 'Catalogue', 'Films', 'Séries', 'Historique', 'Badges', 'Réglages'])
    expect(rubriques({ access: true, request: true, admin: false }, n).map((r) => r.id)).toEqual([undefined, 'catalogue', 'movies', 'series', 'seen', 'badges', 'requests', 'reglages'])
    expect(rubriques({ access: true, request: false, admin: true }, n).at(-1)!.id).toBe('reglages')
  })
  it('plus de rubrique « Téléchargements », même avec la permission', () => {
    expect(rubriques({ access: true, request: true, admin: false, download: true }, n).map((r) => r.id)).toEqual([undefined, 'catalogue', 'movies', 'series', 'seen', 'badges', 'requests', 'reglages'])
  })
  it('aucune rubrique pendant une recherche, « Reprendre » éclaire l’accueil', () => {
    expect(rubriqueActive('requests', 'search')).toBe(false)
    expect(rubriqueActive('requests', 'requests')).toBe(true)
    expect(rubriqueActive(undefined, undefined)).toBe(true)
    expect(rubriqueActive(undefined, 'continue')).toBe(true)
    expect(rubriqueActive(undefined, 'movies')).toBe(false)
    expect(rubriqueActive('movies', 'movies')).toBe(true)
  })
})

describe('catalogue', () => {
  it('un titre revenu à la page suivante ne compte qu’une fois ; un film et une série peuvent partager un numéro', () => {
    const t = (kind: 'movie' | 'series', tmdb_id: number, title: string) => ({ id: null, kind, tmdb_id, title, year: null, present: false })
    expect(sansDoublons([t('movie', 1, 'A'), t('series', 1, 'B'), t('movie', 2, 'C'), t('movie', 1, 'A')]).map((i) => i.title)).toEqual(['A', 'B', 'C'])
  })
})

describe('suivi des demandes', () => {
  it('jauge en trois étapes selon l’état', () => {
    expect(requestSteps('en_attente')).toEqual(['fait', 'vide', 'vide'])
    expect(requestSteps('acceptee')).toEqual(['fait', 'fait', 'vide'])
    expect(requestSteps('disponible')).toEqual(['ok', 'ok', 'ok'])
    expect(requestSteps('refusee')).toEqual(['refus', 'vide', 'vide'])
  })
})
