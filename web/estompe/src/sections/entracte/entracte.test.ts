import { fireEvent, render } from '@testing-library/svelte'
import { describe, expect, it, vi } from 'vitest'
import { ApiError, entracteApi } from '../../lib/api'
import { platform } from '../../lib/platform'
import { ago, coverage, cpuLabel, gauges, octets, personName, qualityLabel, transcodeQuality, type ActivitySystem } from './activite'
import { entracte } from './entracte.svelte'
import { cartes, type NasMesure } from './nas'
import RequestForm from './RequestForm.svelte'
import { changedChoice, failedSends, rubriqueActive, rubriques, requestSteps, sourceLabel, freeSpace, initialChoice, coverageTone, introAnalysed, introCoverage, introLabel, outroShare, introPending, introTone, freshNotifications, requestBody, requestableSeasons, seasonsLabel, sections, splitSearch, stateLabel, stateTone, type IntroSeason, type IntroSeries, type RequestableSeries, type SearchResult, type SendOptions } from './entracte'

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

describe('réglages d’envoi à Radarr ou Sonarr', () => {
  const options = (defaults: SendOptions['defaults']): SendOptions => ({
    folders: [{ path: '/films', free: 5 * 1024 ** 3 }, { path: '/films-4k', free: null }],
    profiles: [{ id: 1, name: 'Any' }, { id: 6, name: 'HD-1080p' }],
    tags: [{ id: 3, label: 'vf' }],
    defaults,
  })

  it('part des réglages habituels du service', () => {
    expect(initialChoice(options({ folder: '/films-4k', profile: 6, tags: [3], availability: 'released' }))).toEqual({ folder: '/films-4k', profile: 6, tags: [3] })
  })

  it('part des réglages du titre déjà présent, et ne garde que les changements', () => {
    const o = options({ folder: '/films-4k', profile: 6, tags: [3], availability: null })
    const actuel = initialChoice(o, { folder: '/films', profile: 1, tags: [] })!
    expect(actuel).toEqual({ folder: '/films', profile: 1, tags: [] })
    expect(changedChoice(actuel, { ...actuel })).toEqual({})
    expect(changedChoice(actuel, { folder: '/films-4k', profile: 1, tags: [3] })).toEqual({ folder: '/films-4k', tags: [3] })
    expect(changedChoice(null, null)).toEqual({})
  })

  it('se rabat sur les premiers proposés et ignore un tag disparu', () => {
    expect(initialChoice(options({ folder: '/ailleurs', profile: null, tags: [8], availability: null }))).toEqual({ folder: '/films', profile: 1, tags: [] })
  })

  it('ne propose rien sans emplacement ou sans profil', () => {
    expect(initialChoice({ ...options({ folder: null, profile: null, tags: [], availability: null }), folders: [] })).toBeNull()
  })

  it('affiche l’espace libre', () => {
    expect(freeSpace(5 * 1024 ** 3)).toBe('5 Go libres')
    expect(freeSpace(1536 * 1024 ** 3)).toBe('1,5 To libres')
    expect(freeSpace(null)).toBe('')
  })
})

describe('états de la détection des intros', () => {
  const saison = (over: Partial<IntroSeason> = {}): IntroSeason => ({ number: 1, episodes: 13, found: 0, state: 'jamais', error: null, updated_at: null, ...over })
  const uneSerie = (...seasons: IntroSeason[]): IntroSeries => ({ id: 's', title: 'Les Veilleurs', year: 2019, seasons })

  it('nomme chaque état en français', () => {
    expect((['jamais', 'en_file', 'en_cours', 'rien', 'erreur'] as const).map((state) => introLabel(saison({ state }))))
      .toEqual(['Jamais analysée', 'En file', 'Analyse en cours', 'Rien trouvé', 'Erreur'])
    expect(introCoverage(saison({ state: 'trouvee', found: 13, outros: 8 }))).toEqual([{ label: 'Intro', n: 13, tone: 'ok' }, { label: 'Générique', n: 8, tone: 'att' }])
    expect(introCoverage(saison({ state: 'trouvee', found: 12 }))[1]).toEqual({ label: 'Générique', n: 0, tone: 'dgr' })
    expect([coverageTone(0, 0), coverageTone(3, 3), coverageTone(4, 3)]).toEqual(['dgr', 'ok', 'ok'])
    const ep = { id: 'e', number: 1, title: 'x', duration: 2000, intro: null, outro: { debut: 1700, fin: 2000 } }
    expect([outroShare(ep), outroShare({ ...ep, outro: null }), outroShare({ ...ep, duration: null })]).toEqual([85, null, null])
    expect([introTone('trouvee'), introTone('erreur'), introTone('en_file'), introTone('en_cours'), introTone('rien'), introTone('jamais')]).toEqual(['ok', 'dgr', 'info', 'info', '', ''])
  })

  it('sait si une série attend son analyse ou en a déjà une', () => {
    expect(introPending(uneSerie(saison(), saison({ state: 'en_file' })))).toBe(true)
    expect(introPending(uneSerie(saison({ state: 'en_cours' })))).toBe(true)
    expect(introPending(uneSerie(saison({ state: 'trouvee' }), saison({ state: 'rien' })))).toBe(false)
    expect(introAnalysed(uneSerie(saison(), saison()))).toBe(false)
    expect(introAnalysed(uneSerie(saison(), saison({ state: 'erreur' })))).toBe(true)
  })
})

describe('rubriques', () => {
  const n = { movies: 12, series: 3, pending: 2 }
  it('quatre rubriques sans permission, « Mes demandes » et « Administration » selon les droits', () => {
    expect(rubriques(undefined, n).map((r) => r.label)).toEqual(['Accueil', 'Films', 'Séries', 'Historique', 'Badges', 'Réglages'])
    expect(rubriques({ access: true, request: true, admin: false }, n).map((r) => r.id)).toEqual([undefined, 'movies', 'series', 'seen', 'badges', 'requests', 'reglages'])
    const admin = rubriques({ access: true, request: false, admin: true }, n).at(-1)!
    expect(admin).toMatchObject({ id: 'admin', count: 2, alerte: true })
    expect(rubriques({ access: true, request: false, admin: true }, { ...n, pending: 0 }).at(-1)!.alerte).toBe(false)
  })
  it('plus de rubrique « Téléchargements », même avec la permission', () => {
    expect(rubriques({ access: true, request: true, admin: false, download: true }, n).map((r) => r.id)).toEqual([undefined, 'movies', 'series', 'seen', 'badges', 'requests', 'reglages'])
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

describe('suivi des demandes', () => {
  it('jauge en trois étapes selon l’état', () => {
    expect(requestSteps('en_attente')).toEqual(['fait', 'vide', 'vide'])
    expect(requestSteps('acceptee')).toEqual(['fait', 'fait', 'vide'])
    expect(requestSteps('disponible')).toEqual(['ok', 'ok', 'ok'])
    expect(requestSteps('refusee')).toEqual(['refus', 'vide', 'vide'])
  })
  it('envois en échec : acceptées, non envoyées, avec une erreur', () => {
    const base = { kind: 'movie' as const, tmdb_id: 1, seasons: null, title: 'T', year: null, poster_url: null, reason: null, created_at: '', updated_at: '' }
    const items = [
      { ...base, id: 'a', state: 'acceptee' as const, sent: false, send_error: 'dossier introuvable' },
      { ...base, id: 'b', state: 'acceptee' as const, sent: true, send_error: null },
      { ...base, id: 'c', state: 'en_attente' as const, send_error: 'x' },
    ]
    expect(failedSends(items).map((r) => r.id)).toEqual(['a'])
  })
  it('nom des sources de synchronisation', () => {
    expect(sourceLabel('tmdb')).toBe('TMDB')
    expect(sourceLabel('radarr')).toBe('Radarr')
    expect(sourceLabel('autre')).toBe('autre')
  })
})

describe('activité', () => {
  const systeme = (over: Partial<ActivitySystem> = {}): ActivitySystem => ({
    cpu: { percent: 42.4, cores: 8, load: [1.5, 0.75, 0.2] },
    memory: { total: 16 * 1024 ** 3, available: 2 * 1024 ** 3 },
    container: { cpus: 3, memory_limit: null, memory_used: 512 * 1024 ** 2 },
    disks: [{ name: 'medias', total: 1000, used: 950, available: 50 }, { name: 'transcoding', total: null, used: null, available: null }],
    transcoding_dir: 0,
    ...over,
  })

  it('jauges du serveur, avec seuils', () => {
    const [cpu, ram, medias, transcodage] = gauges(systeme())
    expect(cpu).toEqual({ label: 'Processeur', percent: 42, detail: '8 cœurs (limité à 3)', tone: '' })
    expect([ram.percent, ram.tone, ram.detail]).toEqual([88, 'att', '14 Go sur 16 Go · dont 512 Mo pour les films'])
    expect([medias.label, medias.percent, medias.tone]).toEqual(['Disque · Médias', 95, 'dgr'])
    expect([transcodage.label, transcodage.percent, transcodage.detail]).toEqual(['Disque · Conversion', null, 'Illisible'])
    expect(gauges(systeme({ cpu: { percent: null, cores: 1, load: null }, container: { cpus: null, memory_limit: null, memory_used: null } }))[0]).toMatchObject({ percent: null, detail: '1 cœur', tone: '' })
  })

  it('libellés des tâches', () => {
    expect(coverage({ covered: 30, duration: 120 })).toBe(25)
    expect(coverage({ covered: 30, duration: null })).toBeNull()
    expect(coverage({ covered: 200, duration: 120 })).toBe(100)
    expect(transcodeQuality({ height: 720, copy: false })).toBe('720p')
    expect(transcodeQuality({ height: null, copy: true })).toBe('Originale, recopiée')
    expect(qualityLabel('original')).toBe('Originale')
    expect([cpuLabel(null), cpuLabel(187.6)]).toEqual(['—', '188 %'])
    expect([octets(null), octets(0), octets(20 * 1024 ** 2)]).toEqual(['—', '0 o', '20 Mo'])
    expect(personName(null)).toBe('inconnu')
    expect(personName({ sub: 'sub-a', name: '' })).toBe('sub-a')
  })

  it('« il y a » relatif', () => {
    const t = Date.parse('2026-12-06T12:00:00Z')
    expect(ago('2026-12-06T11:59:30Z', t)).toBe('à l’instant')
    expect(ago('2026-12-06T11:55:00Z', t)).toBe('il y a 5 min')
    expect(ago('2026-12-06T10:00:00Z', t)).toBe('il y a 2 h')
    expect(ago('2026-12-06T09:45:00Z', t)).toBe('il y a 2 h 15')
    expect(ago('2026-12-04T12:00:00Z', t)).toBe('il y a 2 jours')
    expect(ago(null, t)).toBe('')
  })
})

describe('état du NAS', () => {
  const mesure = (over: Partial<NasMesure> = {}): NasMesure => ({
    horodatage: '2026-12-27T06:43:00+01:00',
    pi: { temperatureC: 44.8, bridage: '0x0', chargeCpu: 0.35, ramUtiliseePct: 21, uptimeS: 86400 },
    disques: [{ nom: 'sdb', temperatureC: 36, smartOk: true, secteursReallouees: 0, secteursEnAttente: 0 }],
    volume: { totalOctets: 4e12, libreOctets: 3.87e12, erreursBtrfs: 0 },
    onduleur: { etat: 'OL', batteriePct: 99, autonomieS: 3880 },
    ...over,
  })
  const tons = (m: NasMesure) => cartes(m).map((c) => c.ton)
  const pi = (over: Partial<NasMesure['pi']>) => tons(mesure({ pi: { ...mesure().pi, ...over } }))[0]
  const disque = (over: Partial<NasMesure['disques'][number]>) => tons(mesure({ disques: [{ ...mesure().disques[0], ...over }] }))[1]
  const volume = (over: Partial<NasMesure['volume']>) => tons(mesure({ volume: { ...mesure().volume, ...over } }))[2]
  const onduleur = (etat: string | null) => tons(mesure({ onduleur: { ...mesure().onduleur, etat } }))[3]

  it('est vert pour la mesure d’exemple', () => {
    expect(tons(mesure())).toEqual(['ok', 'ok', 'ok', 'ok'])
    expect(cartes(mesure()).map((c) => c.valeur)).toEqual(['44,8 °C', '36 °C', '3,87 To libres', 'Sur secteur'])
  })

  it('suit les seuils', () => {
    expect([pi({ temperatureC: 69.9 }), pi({ temperatureC: 70 })]).toEqual(['ok', 'attention'])
    expect([pi({ bridage: '0x50005' }), pi({ bridage: '0x50000' })]).toEqual(['attention', 'ok'])
    expect([44.9, 45, 49.9, 50].map((temperatureC) => disque({ temperatureC }))).toEqual(['ok', 'attention', 'attention', 'danger'])
    expect([disque({ secteursReallouees: 1 }), disque({ secteursEnAttente: 2 }), disque({ smartOk: false })]).toEqual(['attention', 'attention', 'danger'])
    expect([volume({ libreOctets: 0.6e12 }), volume({ libreOctets: 0.59e12 }), volume({ erreursBtrfs: 1 })]).toEqual(['ok', 'attention', 'danger'])
    expect(['OL', 'OL CHRG', 'OB DISCHRG', 'LB'].map(onduleur)).toEqual(['ok', 'attention', 'danger', 'danger'])
  })

  it('signale une valeur illisible sans masquer un état plus grave', () => {
    expect([pi({ temperatureC: null }), onduleur(null), disque({ temperatureC: null, smartOk: false })]).toEqual(['attention', 'attention', 'danger'])
  })
})
