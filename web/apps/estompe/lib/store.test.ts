import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const unauthorized = vi.hoisted(() => ({ fn: null as null | (() => void) }))
const ApiErrorMock = vi.hoisted(() => class extends Error { constructor(public status = 0, public code = '', message = '', public data: Record<string, unknown> = {}) { super(message) } })
const entracteMock = vi.hoisted(() => ({ on: false, me: null as null | { sub: string; name: string; email: string; permissions: { access: boolean; request: boolean; admin: boolean }; push: { web: boolean; fcm: boolean } } }))
vi.mock('./api', () => ({
  api: { changelog: vi.fn(async () => ({ entries: [], unread: 1, seen_at: null })), videos: vi.fn(async () => ({ posts: [], lists: [], sessions: [] })), channelMessages: vi.fn(), deleteMessage: vi.fn(async () => {}), readNotifications: vi.fn(async () => {}), markRead: vi.fn(async () => {}), notifySettings: vi.fn(async () => ({ levels: {}, types: { dm: true, mention: true, channel: true, voice: true }, preview: true, sound: true })), setNotifySettings: vi.fn(async () => {}), reads: vi.fn(async () => []), unread: vi.fn(async () => ({ channels: [], dms: [] })), avatars: vi.fn(async () => ({})), statuses: vi.fn(async () => ({})), banners: vi.fn(async () => ({})), notifications: vi.fn(async () => []), dms: vi.fn(async () => []), blockedUsers: vi.fn(async () => []), servers: vi.fn(async () => []), server: vi.fn(async () => ({ server: { id: 's1', name: 'Amis', owner_id: 'me', icon_version: 0 }, channels: [{ id: 'c1', name: 'général', kind: 'text', position: 1, permissions: ['view_channel'] }], members: [], roles: [], permissions: ['view_channel'] })) },
  ApiError: ApiErrorMock,
  API_URL: '',
  setUnauthorizedHandler: (h: () => void) => { unauthorized.fn = h },
}))
vi.mock('../../entracte/api', async (orig) => ({
  ...(await orig<typeof import('../../entracte/api')>()),
  entracteOn: () => entracteMock.on,
  entracteApi: { me: vi.fn(async () => { if (!entracteMock.me) throw new Error('sans session'); return entracteMock.me }), fcmSubscribe: vi.fn(async () => {}), pushSubscribe: vi.fn(async () => {}), notifications: vi.fn(async () => ({ items: [], last_id: 0 })) },
}))
const sablierMock = vi.hoisted(() => ({ on: false, me: null as null | { sub: string; name: string; email: string; permissions: { access: boolean; admin: boolean }; sections: string[] }, nonVus: 0, attente: Promise.resolve() }))
vi.mock('../../stats/sablier', async (orig) => ({
  ...(await orig<typeof import('../../stats/sablier')>()),
  sablierOn: () => sablierMock.on,
  sablierApi: { me: vi.fn(async () => { await sablierMock.attente; if (!sablierMock.me) throw new TypeError('Failed to fetch'); return sablierMock.me }), nonVus: vi.fn(async () => ({ trophies: sablierMock.nonVus, recaps: 0 })) },
}))
const tirelireMock = vi.hoisted(() => ({ on: false, me: null as null | { sub: string; name: string; email: string; permissions: { access: boolean } } }))
vi.mock('../../tirelire/api', async (orig) => ({
  ...(await orig<typeof import('../../tirelire/api')>()),
  tirelireOn: () => tirelireMock.on,
  tirelireApi: { me: vi.fn(async () => { if (!tirelireMock.me) throw new TypeError('Failed to fetch'); return tirelireMock.me }) },
}))
const tempsReel = vi.hoisted(() => ({ options: null as null | { onOpened?: () => void } }))
vi.mock('./realtime', async (original) => ({ ...(await original<typeof import('./realtime')>()), Realtime: class { constructor(o: { onOpened?: () => void }) { tempsReel.options = o } start() {} stop() {} }, wsUrl: () => '' }))

import '../../../plbls/src/services'
import { app, AppStore } from './store.svelte'
import { entracte } from '../../entracte/entracte.svelte'
import { sablier as etatSablier } from '../../stats/sablier.svelte'
import { tirelire } from '../../tirelire/tirelire.svelte'
import type { RealtimeEvent } from './realtime'
import { platform as web } from '@platform'
import { uploadAttachment } from '../blocks/videos/video'
import { setPlatform } from '../../../socle/lib/platform'
import { serviceInscrit } from '../../../socle/registre'
import { api, ApiError } from './api'
import { avatars } from '../blocks/avatars/avatars.svelte'
import { voice } from '../blocks/vocal/voice.svelte'
import { videos } from '../blocks/videos/videos.svelte'
import { draw } from '../blocks/draw2gether/draw.svelte'
import { pollWinners } from './poll'
import { nouveautes } from './nouveautes.svelte'
import { evenements } from './evenement.svelte'
import { channelNameError } from './channel-create.svelte'
import { BOT_ID, formatVoiceTotal, isBot, oldestSince, voiceTimes } from '../../../socle/lib/format'
import { isVoiceKind, type ChannelKind, type Message } from './types'
import { parseHash, router } from '../../../socle/lib/route.svelte'

const msg = (o: Partial<Message> = {}): Message => ({
  id: '1', channel_id: 'c1', author: { id: 'bob', pseudo: 'bob' }, content: 'salut',
  created_at: '2026-10-13T10:00:00Z', edited_at: null, attachments: [], reactions: [], mentions: [], ...o,
})

let s: AppStore
beforeEach(() => {
  s = new AppStore()
  s.meId = 'me'
  s.pseudo = 'moi'
  s.servers = [{ id: 's1', name: 'Amis', owner_id: 'me', icon_version: 0 }]
  s.details = { s1: { server: s.servers[0], channels: [{ id: 'c1', name: 'général', kind: 'text', position: 1 }], members: [{ id: 'me', pseudo: 'moi', online: true }, { id: 'bob', pseudo: 'bob', online: false }] } }
  s.convs = { 'c:c1': { messages: [], hasMore: false, loading: false, loaded: true } }
})
const ev = (type: string, data: unknown) => s.handleEvent({ type, data } as RealtimeEvent)

describe('accès aux films', () => {
  const avec = async (on: boolean, access: boolean) => {
    entracteMock.on = on
    entracteMock.me = { sub: 'kc-me', name: 'moi', email: '', permissions: { access, request: false, admin: false }, push: { web: false, fcm: false } }
    Object.assign(api, { me: vi.fn(async () => ({ activated: true, allowed: true, id: 'me', pseudo: 'moi', movies: true, blocks: ['films', 'vocal', 'regarder-ensemble'] })) })
    await s.boot().catch(() => {})
    return s.ouvert('films')
  }
  afterEach(() => { entracteMock.on = false; entracteMock.me = null })
  it("suit la permission d'Entracte, jamais l'ancien champ `movies` de /me", async () => {
    expect(await avec(true, true)).toBe(true)
    expect(await avec(true, false)).toBe(false)
    expect(await avec(false, true)).toBe(false)
  })
  it('salon cinéma seulement quand /me l’annonce', async () => {
    await avec(true, true)
    expect(s.cinemaOn).toBe(false)
  })
})

describe('droits annoncés par /me', () => {
  const boot = async (me: Record<string, unknown>) => {
    Object.assign(api, { me: vi.fn(async () => me) })
    await s.boot().catch(() => {})
  }
  it("refuse l'accès à un compte pas encore accepté", async () => {
    await boot({ activated: false, allowed: false, admin: false, rights: [] })
    expect(s.phase).toBe('denied')
  })
  it('déduit les droits des anciens champs sans `rights`', async () => {
    await boot({ activated: false, allowed: false, admin: true })
    expect(s.isAdmin).toBe(true)
  })
})

describe('sections selon les permissions (Entracte)', () => {
  const droits = (access: boolean, request = false, admin = false) => ({ sub: 'kc-me', name: 'moi', email: '', permissions: { access, request, admin }, push: { web: false, fcm: false } })
  const boot = async (me: Record<string, unknown> | 'refus', entracte: ReturnType<typeof droits> | null) => {
    entracteMock.on = true
    entracteMock.me = entracte
    Object.assign(api, { me: vi.fn(async () => { if (me === 'refus') throw Object.assign(new (vi.mocked(ApiErrorMock))(), { status: 401 }); return me }) })
    vi.mocked(api.servers).mockClear()
    history.replaceState(null, '', '#/')
    await s.boot().catch(() => {})
  }
  afterEach(() => { entracteMock.on = false; entracteMock.me = null })

  it('Entracte seul : section Entracte, sans messagerie ni appel à ses routes', async () => {
    await boot({ activated: false, allowed: false, admin: false, rights: [] }, droits(true))
    expect(s.phase).toBe('sections')
    expect(s.ouvert('films')).toBe(true)
    expect(api.servers).not.toHaveBeenCalled()
    expect(location.hash).toBe('#/films')
  })
  it('Estompe seul : messagerie, aucune entrée Entracte', async () => {
    await boot({ activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: ['films', 'vocal', 'regarder-ensemble'], movies: true }, droits(false))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('films')).toBe(false)
  })
  it('Estompe et Entracte : messagerie, la section Entracte remplace l’onglet films', async () => {
    await boot({ activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: [], movies: false, cinema: true }, droits(true, true))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('films')).toBe(true)
    expect(s.cinemaOn).toBe(true)
    expect(entracte.moi?.permissions.request).toBe(true)
  })
  describe('lecteur ouvert (Android)', () => {
    const films = serviceInscrit('films')!
    beforeEach(() => { films.autonome = { connecte: () => !!entracte.moi }; entracte.moi = null })
    afterEach(() => { films.autonome = undefined; entracte.moi = null })
    const estompe = { activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: [] }

    it('serveur choisi injoignable : la section reste, sans panne ni accès retenu', async () => {
      await boot(estompe, null)
      expect(s.phase).toBe('ready')
      expect(s.ouvert('films')).toBe(true)
      expect(s.pannes).toEqual({})
      expect(entracte.moi).toBeNull()
    })
    it('serveur connecté sans la messagerie : la section s’ouvre', async () => {
      await boot({ activated: false, allowed: false, rights: [] }, droits(true))
      expect(s.phase).toBe('sections')
      expect(entracte.moi).not.toBeNull()
    })
    it('serveur non connecté sans la messagerie : le lecteur s’ouvre depuis l’écran d’accès', async () => {
      await boot({ activated: false, allowed: false, rights: [] }, null)
      expect(s.phase).toBe('denied')
      router.relire()
      s.ouvrirLecteur(s.lecteurSeul()!)
      expect(s.phase).toBe('sections')
      expect(location.hash).toBe('#/films')
    })
    it('un serveur connecté ne remplace jamais la connexion à Plbls', async () => {
      await boot('refus', droits(true))
      expect(s.phase).toBe('login')
    })
  })
  it('les notifications d’Entracte suivent la session : relevées une fois ouvert, arrêtées à la déconnexion', async () => {
    const [demarrer, arreter] = [vi.spyOn(entracte, 'start').mockResolvedValue(), vi.spyOn(entracte, 'stop').mockReturnValue()]
    const estompe = { activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: [] }
    await boot(estompe, droits(false))
    await boot(estompe, null)
    expect(demarrer).not.toHaveBeenCalled()
    await boot(estompe, droits(true))
    expect(demarrer).toHaveBeenCalled()
    unauthorized.fn?.()
    expect(arreter).toHaveBeenCalled()
    vi.restoreAllMocks()
  })
  it('aucune des deux : page « aucun accès »', async () => {
    await boot({ activated: false, allowed: false, admin: false, rights: [] }, droits(false))
    expect(s.phase).toBe('denied')
    await boot({ activated: false, allowed: false, admin: false, rights: [] }, null)
    expect(s.phase).toBe('denied')
  })
  it('Entracte joignable quand Estompe refuse la session : section Entracte ; sinon connexion', async () => {
    await boot('refus', droits(true))
    expect(s.phase).toBe('sections')
    await boot('refus', null)
    expect(s.phase).toBe('login')
  })
})

describe('section Stats selon les permissions (Sablier)', () => {
  const sablierMe = (access: boolean, admin = false) => ({ sub: 'kc-me', name: 'moi', email: '', permissions: { access, admin }, sections: access ? ['stats'] : [] })
  const estompe = { activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: ['vocal'] }
  const boot = async (me: ReturnType<typeof sablierMe> | null, on = true) => {
    sablierMock.on = on
    sablierMock.me = me
    Object.assign(api, { me: vi.fn(async () => estompe) })
    history.replaceState(null, '', '#/')
    await s.boot().catch(() => {})
  }
  afterEach(() => { sablierMock.on = false; sablierMock.me = null; sablierMock.nonVus = 0; etatSablier.reinitialiser() })

  it('C1 : avec sablier:access la section est annoncée, sans elle non', async () => {
    await boot(sablierMe(true))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('stats')).toBe(true)
    expect(etatSablier.moi?.sub).toBe('kc-me')
    await boot(sablierMe(false))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('stats')).toBe(false)
  })

  it('C5 : la pastille est lue au démarrage', async () => {
    sablierMock.nonVus = 2
    await boot(sablierMe(true))
    await vi.waitFor(() => expect(etatSablier.pastille).toBe(true))
  })

  it('un service qui ne répond pas ne retarde pas la messagerie, et s’ajoute quand il répond', async () => {
    localStorage.clear()
    let repondre = () => {}
    sablierMock.attente = new Promise<void>((r) => (repondre = r))
    await boot(sablierMe(true))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('stats')).toBe(false)
    expect(s.attentes.stats).toBe(true)
    repondre()
    await vi.waitFor(() => expect(s.attentes.stats).toBeFalsy())
    expect(s.ouvert('stats')).toBe(true)
    sablierMock.attente = Promise.resolve()
  })

  it('C7 : Sablier arrêté, l’app démarre et le dit ; non configuré, elle démarre sans la section', async () => {
    localStorage.clear()
    await boot(null)
    expect(s.phase).toBe('ready')
    expect(s.ouvert('stats')).toBe(true)
    expect(s.pannes.stats).toBe(true)
    expect(etatSablier.moi).toBeNull()
    await boot(sablierMe(true), false)
    expect(s.phase).toBe('ready')
    expect(s.ouvert('stats')).toBe(false)
  })
})

describe('section Tirelire selon les permissions', () => {
  const tirelireMe = (access: boolean) => ({ sub: 'kc-me', name: 'moi', email: '', permissions: { access } })
  const estompe = { activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: ['vocal'] }
  const refus = { activated: false, allowed: false, admin: false, rights: [] }
  const boot = async (me: ReturnType<typeof tirelireMe> | null, on = true, messagerie: Record<string, unknown> = estompe, hash = '#/') => {
    tirelireMock.on = on
    tirelireMock.me = me
    Object.assign(api, { me: vi.fn(async () => messagerie) })
    history.replaceState(null, '', hash)
    window.dispatchEvent(new Event('hashchange'))
    await s.boot().catch(() => {})
  }
  afterEach(() => { tirelireMock.on = false; tirelireMock.me = null; entracteMock.on = false; entracteMock.me = null; history.replaceState(null, '', '#/') })

  it('avec tirelire:access la section est annoncée, sans elle non', async () => {
    await boot(tirelireMe(true))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('tirelire')).toBe(true)
    expect(tirelire.moi?.sub).toBe('kc-me')
    await boot(tirelireMe(false))
    expect(s.phase).toBe('ready')
    expect(s.ouvert('tirelire')).toBe(false)
  })

  it('Tirelire arrêté : l’app démarre et garde l’icône ; non configuré : sans la section', async () => {
    localStorage.clear()
    await boot(null)
    expect(s.phase).toBe('ready')
    expect(s.ouvert('tirelire')).toBe(true)
    expect(s.pannes.tirelire).toBe(true)
    expect(tirelire.moi).toBeNull()
    await boot(tirelireMe(true), false)
    expect(s.phase).toBe('ready')
    expect(s.ouvert('tirelire')).toBe(false)
  })

  it('sans messagerie, Tirelire seul s’ouvre directement ; avec un autre service, on arrive sur l’accueil et une adresse est gardée', async () => {
    await boot(tirelireMe(true), true, refus)
    expect(s.phase).toBe('sections')
    expect(s.compte).toEqual({ sub: 'kc-me', nom: 'moi' })
    expect(location.hash).toBe('#/tirelire')
    entracteMock.on = true
    entracteMock.me = { sub: 'kc-me', name: 'moi', email: '', permissions: { access: true, request: false, admin: false }, push: { web: false, fcm: false } }
    await boot(tirelireMe(true), true, refus)
    expect(s.phase).toBe('sections')
    expect(['', '#/']).toContain(location.hash)
    await boot(tirelireMe(true), true, refus, '#/tirelire/operations')
    expect(s.phase).toBe('sections')
    expect(s.ouvert('tirelire')).toBe(true)
    expect(location.hash).toBe('#/tirelire/operations')
  })
})

describe('« pas le droit » et « ne répond pas » sont deux choses', () => {
  const estompe = { activated: true, allowed: true, id: 'me', pseudo: 'moi', blocks: ['vocal'] }
  const boot = async (hash: string) => {
    tirelireMock.on = true
    Object.assign(api, { me: vi.fn(async () => estompe) })
    history.replaceState(null, '', hash)
    await s.boot()
  }
  const oui = { sub: 'kc-me', name: 'moi', email: '', permissions: { access: true } }
  const revenir = () => { const ici = Date.now(); vi.spyOn(Date, 'now').mockReturnValue(ici + 5000); window.dispatchEvent(new Event('online')) }
  beforeEach(() => localStorage.clear())
  afterEach(() => { vi.restoreAllMocks(); tirelireMock.on = false; tirelireMock.me = null; localStorage.clear(); history.replaceState(null, '', '#/') })

  it('en panne, l’icône et l’adresse restent, puis le service revient seul', async () => {
    tirelireMock.me = null
    await boot('#/tirelire')
    expect(s.ouvert('tirelire')).toBe(true)
    expect(s.pannes.tirelire).toBe(true)
    expect(location.hash).toBe('#/tirelire')
    tirelireMock.me = oui
    revenir()
    await vi.waitFor(() => expect(s.pannes.tirelire).toBeUndefined())
    expect(s.ouvert('tirelire')).toBe(true)
    expect(tirelire.moi?.sub).toBe('kc-me')
  })
  it('un refus déjà connu garde l’icône cachée pendant la panne', async () => {
    tirelireMock.me = { ...oui, permissions: { access: false } }
    await boot('#/')
    expect(s.ouvert('tirelire')).toBe(false)
    tirelireMock.me = null
    await s.boot()
    expect(s.pannes.tirelire).toBe(true)
    expect(s.ouvert('tirelire')).toBe(false)
  })
  it('la messagerie en panne se redemande et rend l’app au retour', async () => {
    const me = vi.fn(async () => estompe as unknown)
    me.mockRejectedValueOnce(Object.assign(new ApiError(503, 'http_503', ''), { status: 503 }))
    Object.assign(api, { me })
    await s.boot()
    expect(s.phase).toBe('panne')
    revenir()
    await vi.waitFor(() => expect(s.phase).toBe('ready'))
    expect(me).toHaveBeenCalledTimes(2)
  })
  it('une conversation en panne le dit et ne se redemande pas en rafale', async () => {
    delete s.convs['c:c1']
    vi.mocked(api.channelMessages).mockReset().mockRejectedValueOnce(Object.assign(new ApiError(503, 'http_503', ''), { status: 503 }))
    await s.open('c:c1')
    await s.open('c:c1')
    expect(api.channelMessages).toHaveBeenCalledTimes(1)
    expect(s.conv('c:c1')).toMatchObject({ loaded: false, echec: 'panne' })
    vi.mocked(api.channelMessages).mockResolvedValueOnce({ messages: [], has_more: false })
    await s.rouvrir('c:c1')
    expect(s.conv('c:c1')).toMatchObject({ loaded: true, messages: [] })
  })
})

describe('tout marquer comme lu', () => {
  const mention = { message_id: '9', channel_id: 'c1', server_id: 's1' } as unknown as AppStore['mentions'][number]
  it('efface tout de suite, et rend tout quand on annule', () => {
    s.unread = { 'c:c1': 3 }
    s.mentions = [mention]
    const { annuler } = s.toutLire(['c:c1'])
    expect(s.unread['c:c1']).toBeUndefined()
    expect(s.mentions).toEqual([])
    annuler()
    expect(s.unread['c:c1']).toBe(3)
    expect(s.mentions).toEqual([mention])
  })
  it('ne prévient le serveur qu’à la validation, sauf pour ce qui est arrivé entre-temps', () => {
    vi.mocked(api.markRead).mockClear()
    s.unread = { 'c:c1': 3, 'c:c2': 1 }
    const { valider } = s.toutLire(['c:c1', 'c:c2'])
    expect(api.markRead).not.toHaveBeenCalled()
    s.unread['c:c2'] = 1
    valider()
    expect(vi.mocked(api.markRead).mock.calls.map((c) => c[0])).toEqual(['c:c1'])
  })
})

describe('nouveautés', () => {
  it('changelog.published recharge les notes de version', async () => {
    ev('changelog.published', { id: 'n1' })
    await vi.waitFor(() => expect(nouveautes.unread).toBe(1))
    expect(api.changelog).toHaveBeenCalled()
  })
})

describe('évènements', () => {
  it('events.updated remplace la liste des décors', () => {
    const noel = { id: 'e1', decor: 'noel', name: 'Noël', starts_on: '2026-12-01', ends_on: '2027-01-06', subtitle: '', message: '' }
    ev('events.updated', { events: [noel] })
    expect(evenements.liste).toEqual([noel])
    ev('events.updated', { events: [] })
    expect(evenements.liste).toEqual([])
  })
})

describe('limites de stockage', () => {
  it('limits.updated remplace les tailles maximales annoncées', () => {
    const avant = s.limits
    ev('limits.updated', { file: 1 << 20, emoji: 64 << 10 })
    expect(s.limits).toEqual({ ...avant, file: 1 << 20, emoji: 64 << 10 })
  })
})

describe('loadFrom', () => {
  const page = (ids: string[], has_more: boolean) => ({ messages: ids.map((id) => msg({ id })), has_more })
  it('loadOlder prévient la liste une fois la page reçue, juste avant d\'ajouter les messages au-dessus', async () => {
    Object.assign(s.convs['c:c1'], { messages: [msg({ id: '99' })], hasMore: true, loading: false })
    let resoudre = (_: unknown) => {}
    vi.mocked(api.channelMessages).mockReturnValueOnce(new Promise((r) => (resoudre = r)) as never)
    const vus: string[][] = []
    const charge = s.loadOlder('c:c1', () => vus.push(s.convs['c:c1'].messages.map((m) => m.id)))
    await Promise.resolve()
    expect(vus).toEqual([])
    resoudre(page(['97', '98'], false))
    await charge
    expect(vus).toEqual([['99']])
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['97', '98', '99'])
  })
  it('remplace l\'historique par les messages depuis le message visé jusqu\'au présent, en gardant ceux arrivés entre-temps', async () => {
    s.convs['c:c1'].messages = [msg({ id: '99' }), msg({ id: '101' })]
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page(['5', '6'], true)).mockResolvedValueOnce(page(['7'], false))
    expect(await s.loadFrom('c:c1', '5')).toBe(true)
    expect(vi.mocked(api.channelMessages).mock.calls.map((c) => c[3])).toEqual(['4', '6'])
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['5', '6', '7', '99', '101'])
    expect(s.convs['c:c1'].hasMore).toBe(true)
  })
  it('charge depuis le premier message postérieur au dernier lu', async () => {
    s.convs['c:c1'].messages = [msg({ id: '99' })]
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page(['42', '43'], false))
    expect(await s.loadAfter('c:c1', '40')).toBe(true)
    expect(vi.mocked(api.channelMessages).mock.calls.at(-1)?.[3]).toBe('40')
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['42', '43', '99'])
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page([], false))
    expect(await s.loadAfter('c:c1', '200')).toBe(false)
  })
  it('laisse l\'historique intact si le message n\'existe plus', async () => {
    s.convs['c:c1'].messages = [msg({ id: '99' })]
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page(['7'], false))
    expect(await s.loadFrom('c:c1', '5')).toBe(false)
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['99'])
  })
})

describe('messages reçus pendant un chargement', () => {
  const page = (ids: string[], has_more = false) => ({ messages: ids.map((id) => msg({ id })), has_more })
  const ids = () => s.convs['c:c1'].messages.map((m) => m.id)
  let repondre: ((v: unknown) => void) | undefined
  const enCours = () => vi.mocked(api.channelMessages).mockImplementationOnce((() => new Promise((r) => (repondre = r))) as never)
  beforeEach(() => { repondre = undefined; vi.mocked(api.markRead).mockClear(); vi.spyOn(document, 'hasFocus').mockReturnValue(true); vi.useFakeTimers() })
  afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks() })

  it('un message arrivé pendant l\'ouverture du salon s\'affiche, et la lecture va jusqu\'à lui', async () => {
    s.convs = {}
    enCours()
    const ouvert = s.open('c:c1')
    ev('message.created', msg({ id: '10' }))
    vi.advanceTimersByTime(1000)
    expect(api.markRead).not.toHaveBeenCalled()
    repondre!(page(['8', '9']))
    await ouvert
    expect(ids()).toEqual(['8', '9', '10'])
    vi.advanceTimersByTime(1000)
    expect(api.markRead).toHaveBeenLastCalledWith('c:c1', '10')
  })
  it('une suppression et une modification arrivées pendant l\'ouverture sont appliquées', async () => {
    s.convs = {}
    enCours()
    const ouvert = s.open('c:c1')
    ev('message.deleted', { id: '8', channel_id: 'c1' })
    ev('message.updated', msg({ id: '9', content: 'corrigé' }))
    repondre!(page(['8', '9']))
    await ouvert
    expect(s.convs['c:c1'].messages.map((m) => [m.id, m.content])).toEqual([['9', 'corrigé']])
  })
  it('après une longue coupure, un message reçu pendant la relecture ne cache pas le trou', async () => {
    s.convs['c:c1'].messages = [msg({ id: '10' })]
    enCours()
    const relu = (s as unknown as { rattraperMessages(): Promise<void> }).rattraperMessages()
    await vi.waitFor(() => expect(repondre).toBeDefined())
    ev('message.created', msg({ id: '90' }))
    repondre!(page(['80', '81'], true))
    await relu
    expect(ids()).toEqual(['80', '81', '90'])
    expect(s.convs['c:c1'].hasMore).toBe(true)
  })
  it('range un message arrivé en retard à sa place', () => {
    ev('message.created', msg({ id: '9' }))
    ev('message.created', msg({ id: '11' }))
    ev('message.created', msg({ id: '10' }))
    expect(ids()).toEqual(['9', '10', '11'])
  })
  it('« Marquer comme lu » vaut pour toute la conversation', () => {
    s.convs['c:c1'].messages = [msg({ id: '10' })]
    s.readConv('c:c1')
    vi.advanceTimersByTime(1000)
    expect(api.markRead).toHaveBeenLastCalledWith('c:c1', undefined)
  })
})

describe('resynchronisation après une reconnexion', () => {
  const page = (ids: string[], has_more: boolean) => ({ messages: ids.map((id) => msg({ id, content: 'frais ' + id })), has_more })
  beforeEach(() => { Object.assign(api, { me: vi.fn(async () => null) }) })
  it('garde l\'historique déjà chargé au-dessus de la dernière page et la met à jour', async () => {
    s.convs['c:c1'] = { messages: ['10', '11', '12', '13', '14'].map((id) => msg({ id })), hasMore: true, loading: false, loaded: true }
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page(['12', '14', '15'], true))
    await s.resync()
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['10', '11', '12', '14', '15'])
    expect(s.convs['c:c1'].messages.map((m) => m.content)).toEqual(['salut', 'salut', 'frais 12', 'frais 14', 'frais 15'])
    expect(s.convs['c:c1'].hasMore).toBe(true)
  })
  it('garde les objets des messages inchangés', async () => {
    s.convs['c:c1'] = { messages: ['10', '11'].map((id) => msg({ id })), hasMore: false, loading: false, loaded: true }
    const avant = s.convs['c:c1'].messages[0]
    vi.mocked(api.channelMessages).mockResolvedValueOnce({ messages: [msg({ id: '10' }), msg({ id: '11', content: 'modifié' })], has_more: false })
    await s.resync()
    expect(s.convs['c:c1'].messages[0] === avant).toBe(true)
    expect(s.convs['c:c1'].messages[1].content).toBe('modifié')
  })
  it('repart de la dernière page s\'il manque des messages entre l\'historique et elle', async () => {
    s.convs['c:c1'] = { messages: ['10', '11'].map((id) => msg({ id })), hasMore: false, loading: false, loaded: true }
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page(['80', '81'], true))
    await s.resync()
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['80', '81'])
    expect(s.convs['c:c1'].hasMore).toBe(true)
  })
})

describe('ligne « Nouveaux messages » à l\'ouverture', () => {
  it('se place après le dernier message lu annoncé par /unread', async () => {
    vi.mocked(api.unread).mockResolvedValueOnce({ channels: ['c1'], dms: [], counts: { c1: 3 }, last_read: { c1: '40' } })
    await s.loadAll()
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toEqual({ apres: '40', n: 3 })
  })
  it('se place avant le premier message arrivé non lu', async () => {
    ev('message.created', msg({ id: '50' }))
    ev('message.created', msg({ id: '51' }))
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toEqual({ apres: '49', n: 2 })
  })
  it('suit ma lecture faite ailleurs et disparaît quand la conversation est rouverte sans non lu', async () => {
    ev('read.updated', { channel_id: 'c1', user_id: 'me', pseudo: 'moi', last_id: '60', read_at: '' })
    s.unread['c:c1'] = 2
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toEqual({ apres: '60', n: 2 })
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toEqual({ apres: '60', n: 2 })
    await s.open(null)
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toBeUndefined()
  })
  it('absente quand rien n\'est non lu, retirée sur demande', async () => {
    await s.open('c:c1')
    expect(s.nouveaux['c:c1']).toBeUndefined()
    s.unread['c:c1'] = 1
    await s.open('c:c1')
    s.oublierNouveaux('c:c1')
    expect(s.nouveaux['c:c1']).toBeUndefined()
  })
})

describe('envoi d\'un message', () => {
  const page = (messages: Message[]) => ({ messages, has_more: false })
  const poster = vi.fn()
  const coupure = () => new TypeError('Failed to fetch')
  beforeEach(() => {
    poster.mockReset()
    Object.assign(api, { sendChannelMessage: poster })
    s.current = 'c:c1'
    localStorage.clear()
  })
  const reponse = (id: string, envoi: string) => msg({ id, envoi_id: envoi, author: { id: 'me', pseudo: 'moi' } })

  it('affiche le message en attente, puis le remplace par celui du serveur', async () => {
    poster.mockImplementation(async (...a: unknown[]) => reponse('7', a[5] as string))
    const fini = s.envoyer('c:c1', 'salut')
    expect(s.envois.de('c:c1').map((e) => [e.content, e.erreur])).toEqual([['salut', undefined]])
    await fini
    expect(s.envois.de('c:c1')).toEqual([])
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['7'])
  })
  it('après une coupure, « Réessayer » reprend le même identifiant d\'envoi', async () => {
    poster.mockRejectedValueOnce(coupure())
    await s.envoyer('c:c1', 'salut')
    const [e] = s.envois.de('c:c1')
    expect(e.erreur).toBe('Connexion au serveur impossible.')
    poster.mockImplementation(async (...a: unknown[]) => reponse('7', a[5] as string))
    await s.envois.relancer(e.id)
    expect(poster.mock.calls[1][5]).toBe(poster.mock.calls[0][5])
    expect(s.envois.liste).toEqual([])
  })
  it('un message enregistré malgré la coupure retire son envoi en attente', async () => {
    poster.mockRejectedValueOnce(coupure())
    await s.envoyer('c:c1', 'salut')
    ev('message.created', reponse('7', s.envois.liste[0].id))
    expect(s.envois.liste).toEqual([])
    expect(s.convs['c:c1'].messages).toHaveLength(1)
    poster.mockRejectedValueOnce(coupure())
    await s.envoyer('c:c1', 'encore')
    delete s.convs['c:c1']
    vi.mocked(api.channelMessages).mockResolvedValueOnce(page([reponse('8', s.envois.liste[0].id)]))
    await s.open('c:c1')
    expect(s.envois.liste).toEqual([])
  })
  it('les messages d\'une conversation partent un par un, dans l\'ordre', async () => {
    const attente: (() => void)[] = []
    poster.mockImplementation((...a: unknown[]) => new Promise((r) => attente.push(() => r(reponse(String(attente.length), a[5] as string)))))
    void s.envoyer('c:c1', 'un')
    const fin = s.envoyer('c:c1', 'deux')
    await vi.waitFor(() => expect(poster).toHaveBeenCalledTimes(1))
    expect(poster.mock.calls[0][1]).toBe('un')
    attente[0]()
    await vi.waitFor(() => expect(poster).toHaveBeenCalledTimes(2))
    attente[1]()
    await fin
    expect(s.envois.liste).toEqual([])
  })
  it('un envoi non abouti survit au rechargement de l\'app', async () => {
    s.envois.restaurer('me')
    poster.mockRejectedValueOnce(coupure())
    await s.envoyer('c:c1', 'dans le métro')
    const apres = new AppStore()
    apres.envois.restaurer('me')
    expect(apres.envois.de('c:c1')).toMatchObject([{ content: 'dans le métro', erreur: 'Connexion au serveur impossible.' }])
  })
  it('un message envoyé avant la fin du fichier part seul, et le fichier ne part qu\'une fois', async () => {
    let arrive: (a: unknown) => void = () => {}
    const upload = vi.fn(() => new Promise((r) => (arrive = r)))
    Object.assign(api, { upload })
    poster.mockImplementation(async (...a: unknown[]) => reponse('7', a[5] as string))
    const file = new File(['x'], 'plage.txt')
    const deja = uploadAttachment(file)
    const fin = s.envoyer('c:c1', 'la plage', [{ key: 1, name: 'plage.txt', size: 1, file }])
    await s.envoyer('c:c1', 'et un mot')
    expect(poster.mock.calls.map((c) => c[1])).toEqual(['et un mot'])
    arrive({ id: 'f1' })
    await Promise.all([deja, fin])
    expect(upload).toHaveBeenCalledTimes(1)
    expect(poster.mock.calls[1].slice(1, 3)).toEqual(['la plage', ['f1']])
    expect(s.envois.liste).toEqual([])
  })
  it('un fichier trop lourd le dit, sans proposer de réessayer', async () => {
    app.limits = { ...app.limits, file: 10 << 20, video: 100 << 20 }
    await s.envoyer('c:c1', '', [{ key: 1, name: 'gros.zip', size: 1, file: Object.defineProperty(new File(['x'], 'gros.zip'), 'size', { value: 200 << 20 }) }])
    expect(poster).not.toHaveBeenCalled()
    expect(s.envois.liste[0]).toMatchObject({ definitif: true, erreur: expect.stringMatching(/^Trop lourd/) })
  })
  it('le mode lent dit quand le message pourra partir', async () => {
    poster.mockRejectedValueOnce(Object.assign(new ApiError(429, 'slowmode', ''), { status: 429, code: 'slowmode', message: 'Mode lent.', data: { retry_after: 24 } }))
    await s.envoyer('c:c1', 'vite')
    expect(Math.round((s.envois.liste[0].attendre! - Date.now()) / 1000)).toBe(24)
  })
  it('envoyer en privé remonte la conversation', async () => {
    s.dms = [{ id: '1', other: { id: 'a', pseudo: 'a' } }, { id: '2', other: { id: 'b', pseudo: 'b' } }] as never
    Object.assign(api, { sendDMMessage: vi.fn(async (...a: unknown[]) => msg({ id: '9', channel_id: undefined, dm_id: '2', envoi_id: a[5] as string, author: { id: 'me', pseudo: 'moi' } })) })
    await s.envoyer('d:2', 'coucou')
    expect(s.dms.map((d) => d.id)).toEqual(['2', '1'])
  })
  it('renvoie une pièce jointe que le serveur a effacée entre-temps', async () => {
    const upload = vi.fn(async () => ({ id: 'f2' }))
    Object.assign(api, { upload })
    poster.mockRejectedValueOnce(Object.assign(new ApiError(400, 'invalid_files', ''), { status: 400, code: 'invalid_files' }))
    poster.mockImplementationOnce(async (...a: unknown[]) => reponse('7', a[5] as string))
    await s.envoyer('c:c1', '', [{ key: 1, id: 'f1', name: 'a.txt', size: 1, file: new File(['a'], 'a.txt', { type: 'text/plain' }) }])
    expect(poster.mock.calls.map((c) => c[2])).toEqual([['f1'], ['f2']])
    expect(s.envois.liste).toEqual([])
  })
})

describe('messages', () => {
  it('ajoute un message reçu une seule fois, même s\'il est aussi renvoyé par l\'envoi', () => {
    ev('message.created', msg())
    ev('message.created', msg())
    expect(s.convs['c:c1'].messages).toHaveLength(1)
  })
  it('ne charge rien pour une conversation jamais ouverte', () => {
    ev('message.created', msg({ channel_id: 'c2' }))
    expect(s.convs['c:c2']).toBeUndefined()
    expect(s.unread['c:c2']).toBe(1) // mais la pastille apparaît
  })
  it('marque non lu seulement hors de la conversation ouverte et jamais ses propres messages', () => {
    s.current = 'c:c1'
    ev('message.created', msg({ id: '1' }))
    expect(s.unread['c:c1']).toBeUndefined()
    s.current = null
    ev('message.created', msg({ id: '2', author: { id: 'me', pseudo: 'moi' } }))
    expect(s.unread['c:c1']).toBeUndefined()
    ev('message.created', msg({ id: '3' }))
    expect(s.unread['c:c1']).toBe(1)
  })
  it('affiche la notification décidée par le serveur', async () => {
    const notify = await import('../blocks/notifications/notify')
    const show = vi.spyOn(notify, 'showNotification').mockImplementation(() => {})
    s.current = 'c:c1'
    ev('notification', { title: 'a', body: '', tag: 't', url: '/#/s/s1/c1', conv: 'c:c1', msg: '1', kind: 'channel', silent: false })
    expect(show).toHaveBeenCalledWith(expect.objectContaining({ tag: 't' }), true, '')
    show.mockRestore()
  })
  it('applique les réglages de notifications reçus d\'un autre appareil', () => {
    ev('notify_settings.updated', { levels: { s1: 'none' }, types: { dm: true, mention: true, channel: false, voice: true }, preview: false, sound: false })
    expect(s.notifySettings.levels.s1).toBe('none')
    expect(s.notifySettings.preview).toBe(false)
  })
  it('enregistre les réglages et les rétablit en cas d\'erreur', async () => {
    const { api } = await import('./api')
    await s.loadNotifySettings()
    await s.saveNotifySettings({ sound: false })
    expect(s.notifySettings.sound).toBe(false)
    expect(api.setNotifySettings).toHaveBeenLastCalledWith(expect.objectContaining({ sound: false, preview: true }))
    vi.mocked(api.setNotifySettings).mockRejectedValueOnce(new Error('x'))
    await expect(s.saveNotifySettings({ preview: false })).rejects.toThrow()
    expect(s.notifySettings.preview).toBe(true)
  })
  it('n’enregistre aucun réglage de notifications tant qu’ils n’ont pas été lus', async () => {
    const { api } = await import('./api')
    vi.mocked(api.notifySettings).mockRejectedValueOnce(new Error('503'))
    await s.loadNotifySettings()
    expect(s.notifyLus).toBe(false)
    vi.mocked(api.setNotifySettings).mockClear()
    await expect(s.saveNotifySettings({ sound: false })).rejects.toThrow()
    expect(api.setNotifySettings).not.toHaveBeenCalled()
    await s.loadNotifySettings()
    await s.saveNotifySettings({ sound: false })
    expect(api.setNotifySettings).toHaveBeenCalledTimes(1)
  })
  it('conserve ses propres réactions lors d\'une modification', () => {
    s.convs['c:c1'].messages = [msg({ reactions: [{ emoji: '👍', count: 2, me: true, users: [] }] })]
    // l'évènement porte les réactions vues par l'auteur de la modification : elles ne doivent pas écraser les nôtres
    ev('message.updated', msg({ content: 'modifié', edited_at: 'x', reactions: [{ emoji: '👍', count: 2, me: false, users: [] }] }))
    const m = s.convs['c:c1'].messages[0]
    expect(m.content).toBe('modifié')
    expect(m.reactions[0].me).toBe(true)
  })
  it('retire le message dès que l\'API confirme la suppression, et le garde en cas d\'erreur', async () => {
    const { api } = await import('./api')
    s.convs['c:c1'].messages = [msg()]
    vi.mocked(api.deleteMessage).mockRejectedValueOnce(new Error('non'))
    await expect(s.deleteMessage('c:c1', '1')).rejects.toThrow()
    expect(s.convs['c:c1'].messages).toHaveLength(1)
    await s.deleteMessage('c:c1', '1')
    expect(s.convs['c:c1'].messages).toHaveLength(0)
  })
  it('met à jour puis retire la citation d\'un message modifié puis supprimé', () => {
    const reply_to = { id: '1', author: { id: 'bob', pseudo: 'bob' }, content: 'avant' }
    s.convs['c:c1'].messages = [msg({ id: '1' }), msg({ id: '2', reply_to })]
    s.reply = { key: 'c:c1', message: s.convs['c:c1'].messages[0] }
    ev('message.updated', msg({ id: '1', content: 'é'.repeat(130) }))
    expect(s.convs['c:c1'].messages[1].reply_to?.content).toBe('é'.repeat(120))
    ev('message.deleted', { id: '1', channel_id: 'c1' })
    expect(s.convs['c:c1'].messages[0].reply_to).toBeNull()
    expect(s.reply).toBeNull()
  })
  it('retire un message supprimé et ses mentions', () => {
    s.convs['c:c1'].messages = [msg()]
    s.mentions = [{ message_id: '1', channel_id: 'c1', author: { id: 'bob', pseudo: 'bob' }, content: '', created_at: '' }]
    ev('message.deleted', { id: '1', channel_id: 'c1' })
    expect(s.convs['c:c1'].messages).toHaveLength(0)
    expect(s.mentions).toHaveLength(0)
  })
})

describe('perte de session', () => {
  it('quitte le vocal et affiche la connexion', () => {
    const leave = vi.spyOn(voice, 'leave').mockResolvedValue()
    s.phase = 'ready'
    unauthorized.fn!()
    expect(s.phase).toBe('login')
    expect(leave).toHaveBeenCalledTimes(1)
  })
})

describe('accusés de lecture', () => {
  const read = (user_id: string, last_id: string, read_at = '2026-10-13T10:05:00Z') => ev('read.updated', { channel_id: 'c1', user_id, pseudo: user_id, last_id, read_at })
  beforeEach(() => {
    s.convs['c:c1'].messages = [msg({ id: '9' }), msg({ id: '10' }), msg({ id: '11' })]
  })
  it('place chaque personne sous son dernier message vu, sans soi-même', () => {
    read('bob', '10')
    read('me', '11')
    expect(Object.keys(s.readers('c:c1'))).toEqual(['10'])
  })
  it('déplace l\'avatar vers un message plus récent (ids comparés comme des entiers)', () => {
    read('bob', '9')
    expect(Object.keys(s.readers('c:c1'))).toEqual(['9'])
    read('bob', '11')
    expect(Object.keys(s.readers('c:c1'))).toEqual(['11'])
  })
  it('retombe sur le message chargé précédent si le dernier vu n\'est plus affiché', () => {
    read('bob', '100')
    expect(Object.keys(s.readers('c:c1'))).toEqual(['11'])
  })
})

describe('lecture depuis un autre appareil', () => {
  it('efface la pastille et les mentions de la conversation quand mon compte la lit ailleurs', () => {
    s.unread['c:c1'] = 3
    s.mentions = [{ message_id: '5', channel_id: 'c1', server_id: 's1', author: { id: 'bob', pseudo: 'bob' }, content: 'yo', created_at: '' } as never]
    ev('read.updated', { channel_id: 'c1', user_id: 'bob', pseudo: 'bob', last_id: '5', read_at: '' })
    expect(s.unread['c:c1']).toBe(3)
    ev('read.updated', { channel_id: 'c1', user_id: 'me', pseudo: 'moi', last_id: '5', read_at: '' })
    expect(s.unread['c:c1']).toBeUndefined()
    expect(s.totalNotifs).toBe(0)
  })
})

describe('pastille de l\'icône', () => {
  const notif = (o: object) => ev('notification', { title: 'bob', body: 'yo', tag: 't', url: '/#/', kind: 'dm', conv: 'd:d1', msg: '20', silent: true, ...o })
  afterEach(() => vi.restoreAllMocks())
  it('compte les messages notifiés jusqu\'à la lecture, sans compter deux fois une mention', () => {
    notif({})
    notif({ kind: 'channel', conv: 'c:c1', msg: '21' })
    expect(s.totalNotifs).toBe(2)
    ev('mention', msg({ id: '21', mentions: ['me'] }))
    expect(s.totalNotifs).toBe(2)
    s.readConv('c:c1')
    expect(s.totalNotifs).toBe(1)
    ev('read.updated', { dm_id: 'd1', user_id: 'me', pseudo: 'moi', last_id: '20', read_at: '' })
    expect(s.totalNotifs).toBe(0)
  })
  it('compte la conversation affichée si la fenêtre n\'a pas le focus, et l\'efface au retour', () => {
    const focus = vi.spyOn(document, 'hasFocus').mockReturnValue(false)
    s.current = 'd:d1'
    notif({})
    expect(s.totalNotifs).toBe(1)
    focus.mockReturnValue(true)
    window.dispatchEvent(new Event('focus'))
    expect(s.totalNotifs).toBe(0)
    notif({ msg: '22' })
    expect(s.totalNotifs).toBe(0)
  })
  it('ignore l\'activité vocale, qui ne se lit pas', () => {
    notif({ kind: 'voice', conv: 'c:c1', msg: undefined })
    expect(s.totalNotifs).toBe(0)
  })
  it('reprend au démarrage les messages privés non lus, sauf en sourdine', async () => {
    vi.mocked(api.unread).mockResolvedValueOnce({ channels: ['c1'], dms: ['d1', 'd2'], counts: { c1: 4, d1: 2, d2: 5 } } as never)
    await s.loadAll()
    s.notifySettings.levels = { d2: 'none' }
    expect(s.totalNotifs).toBe(2)
  })
})

describe('notification de la plateforme', () => {
  it('retire la notification de la conversation qu\'on ouvre ou qu\'on lit', async () => {
    const cancel = vi.fn()
    setPlatform({ ...web, cancelNotification: cancel })
    s.readConv('c:c1')
    expect(cancel).toHaveBeenCalledWith('c:c1')
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    await s.open('c:c1')
    expect(cancel).toHaveBeenCalledTimes(2)
    setPlatform(web)
  })
})

describe('réactions', () => {
  beforeEach(() => { s.convs['c:c1'].messages = [msg()] })
  it('compte les réactions des autres et distingue les siennes', () => {
    ev('reaction.updated', { message_id: '1', emoji: '👍', user_id: 'bob', pseudo: 'bob', added: true })
    ev('reaction.updated', { message_id: '1', emoji: '👍', user_id: 'me', added: true })
    expect(s.convs['c:c1'].messages[0].reactions).toEqual([{ emoji: '👍', count: 2, me: true, users: [{ id: 'bob', pseudo: 'bob' }, { id: 'me', pseudo: '' }] }])
    ev('reaction.updated', { message_id: '1', emoji: '👍', user_id: 'bob', added: false })
    expect(s.convs['c:c1'].messages[0].reactions).toEqual([{ emoji: '👍', count: 1, me: true, users: [{ id: 'me', pseudo: '' }] }])
    ev('reaction.updated', { message_id: '1', emoji: '👍', user_id: 'me', added: false })
    expect(s.convs['c:c1'].messages[0].reactions).toEqual([])
  })
  it('ne compte pas deux fois sa propre réaction (mise à jour locale puis évènement)', () => {
    s.convs['c:c1'].messages[0].reactions = [{ emoji: '👍', count: 1, me: true, users: [{ id: 'me', pseudo: 'moi' }] }]
    ev('reaction.updated', { message_id: '1', emoji: '👍', user_id: 'me', added: true })
    expect(s.convs['c:c1'].messages[0].reactions[0].count).toBe(1)
    s.convs['c:c1'].messages[0].reactions = []
    ev('reaction.updated', { message_id: '1', emoji: '❤️', user_id: 'me', added: false })
    expect(s.convs['c:c1'].messages[0].reactions).toEqual([])
  })
})

describe('sondages', () => {
  it('reprend les totaux de l\'évènement et ne marque « me » que pour son propre vote', () => {
    s.convs['c:c1'].messages = [{ ...msg(), poll: { multiple: false, closes_at: null, created_by: { id: 'bob', pseudo: 'bob' }, options: [{ id: '5', label: 'a', votes: 0, me: false }, { id: '6', label: 'b', votes: 0, me: false }] } }]
    ev('poll.voted', { message_id: '1', user_id: 'bob', options: ['5'], counts: { '5': 1, '6': 0 } })
    expect(s.convs['c:c1'].messages[0].poll!.options.map((o) => [o.votes, o.me])).toEqual([[1, false], [0, false]])
    ev('poll.voted', { message_id: '1', user_id: 'me', options: ['6'], counts: { '5': 1, '6': 1 } })
    expect(s.convs['c:c1'].messages[0].poll!.options.map((o) => [o.votes, o.me])).toEqual([[1, false], [1, true]])
  })
})

describe('résultat de sondage', () => {
  const opt = (id: string, votes: number) => ({ id, label: id, votes, me: false })
  it('met en avant les choix en tête, ex æquo compris, et aucun sans vote', () => {
    expect(pollWinners([opt('a', 2), opt('b', 3), opt('c', 3)])).toEqual(['b', 'c'])
    expect(pollWinners([opt('a', 0), opt('b', 0)])).toEqual([])
  })
})

describe('clôture de sondage', () => {
  it('marque le sondage clos', () => {
    s.convs['c:c1'].messages = [{ ...msg(), poll: { multiple: false, closes_at: null, created_by: { id: 'bob', pseudo: 'bob' }, options: [] } }]
    ev('poll.closed', { message_id: '1', closes_at: '2026-01-01T00:00:00Z' })
    expect(s.convs['c:c1'].messages[0].poll!.closes_at).toBe('2026-01-01T00:00:00Z')
  })
})

describe('serveurs, membres et présence', () => {
  it('suit la présence', () => {
    ev('presence.snapshot', { online: ['bob'] })
    expect(s.online.bob).toBe(true)
    ev('presence', { user_id: 'bob', online: false })
    expect(s.online.bob).toBeUndefined()
  })
  it('suit le jeu en cours des autres', () => {
    ev('presence.snapshot', { online: ['bob'], activities: { bob: 'PokeMMO' } })
    expect(s.activityOf('bob')).toBe('PokeMMO')
    ev('activity.updated', { user_id: 'bob', name: null })
    expect(s.activityOf('bob')).toBe('')
    ev('activity.updated', { user_id: 'bob', name: 'Factorio' })
    ev('presence', { user_id: 'bob', online: false })
    expect(s.activityOf('bob')).toBe('')
  })
  it('affiche un arrivant déjà en ligne comme tel', () => {
    ev('member.joined', { server_id: 's1', member: { id: 'carol', pseudo: 'carol', online: true } })
    expect(s.details.s1.members.find((m) => m.id === 'carol')?.online).toBe(true)
    expect(s.online.carol).toBe(true)
    ev('member.joined', { server_id: 's1', member: { id: 'carol', pseudo: 'carol', online: true } })
    expect(s.details.s1.members.filter((m) => m.id === 'carol')).toHaveLength(1)
  })
  it('charge le profil complet d\'un arrivant : photo, statut, bannière', async () => {
    vi.mocked(api.avatars).mockClear()
    vi.mocked(api.statuses).mockClear().mockResolvedValueOnce({ carol: 'dnd' })
    vi.mocked(api.banners).mockClear().mockResolvedValueOnce({ carol: '#112233' })
    vi.mocked(api.server).mockResolvedValueOnce({ server: s.servers[0], channels: s.details.s1.channels, members: [...s.details.s1.members, { id: 'carol', pseudo: 'carol', online: true, banner_color: '#112233' }], roles: [], permissions: [] })
    ev('member.joined', { server_id: 's1', member: { id: 'carol', pseudo: 'carol', online: true } })
    expect(api.avatars).toHaveBeenCalledTimes(1)
    await vi.waitFor(() => expect(s.statuses.carol).toBe('dnd'))
    await vi.waitFor(() => expect(s.details.s1.members.find((m) => m.id === 'carol')?.banner_color).toBe('#112233'))
    await vi.waitFor(() => expect(s.banners.carol).toBe('#112233'))
  })
  it('charge photos et statuts des membres d\'un serveur que je viens de rejoindre', async () => {
    vi.mocked(api.avatars).mockClear()
    vi.mocked(api.statuses).mockClear().mockResolvedValueOnce({ zoe: 'idle' })
    vi.mocked(api.servers).mockResolvedValueOnce([...s.servers, { id: 's2', name: 'Autres', owner_id: 'zoe', icon_version: 0 }])
    ev('member.joined', { server_id: 's2', member: { id: 'me', pseudo: 'moi', online: true } })
    await vi.waitFor(() => expect(s.details.s2).toBeDefined())
    expect(api.avatars).toHaveBeenCalledTimes(1)
    await vi.waitFor(() => expect(s.statuses.zoe).toBe('idle'))
  })
  it('charge photo et statut d\'un nouveau correspondant en message privé', async () => {
    vi.mocked(api.avatars).mockClear()
    vi.mocked(api.statuses).mockClear().mockResolvedValue({ dan: 'idle' })
    const dm = { id: 'd9', other: { id: 'dan', pseudo: 'dan' }, online: false }
    vi.mocked(api.dms).mockResolvedValueOnce([dm])
    ev('message.created', msg({ id: '50', channel_id: undefined, dm_id: 'd9', author: { id: 'dan', pseudo: 'dan' } }))
    await vi.waitFor(() => expect(s.dms.map((d) => d.id)).toEqual(['d9']))
    expect(api.avatars).toHaveBeenCalledTimes(1)
    await vi.waitFor(() => expect(s.statuses.dan).toBe('idle'))
    s.dms = []
    s.addDm({ ...dm, online: true })
    s.addDm(dm)
    expect(s.dms).toHaveLength(1)
    expect(s.online.dan).toBe(true)
    expect(api.avatars).toHaveBeenCalledTimes(2)
    vi.mocked(api.statuses).mockReset().mockResolvedValue({})
  })
  it('suit le dernier message de chaque conversation privée : arrivé, modifié, supprimé', async () => {
    const dernier = (id: string, content: string) => ({ id, author_id: 'dan', content, created_at: '2026-01-01T00:00:00Z' })
    const dm = { id: 'd9', other: { id: 'dan', pseudo: 'dan' }, online: false }
    s.dms = [{ ...dm, last_message: dernier('10', 'avant') }]
    const prive = (id: string, content: string) => msg({ id, content, channel_id: undefined, dm_id: 'd9', author: { id: 'dan', pseudo: 'dan' } })
    ev('message.created', prive('11', 'coucou'))
    expect(s.dms[0].last_message).toMatchObject({ id: '11', author_id: 'dan', content: 'coucou' })
    ev('message.updated', prive('11', 'coucou !'))
    expect(s.dms[0].last_message?.content).toBe('coucou !')
    ev('message.updated', prive('10', 'vieux'))
    expect(s.dms[0].last_message?.content).toBe('coucou !')
    vi.mocked(api.dms).mockResolvedValueOnce([{ ...dm, last_message: dernier('10', 'avant') }])
    ev('message.deleted', { id: '11', dm_id: 'd9' })
    await vi.waitFor(() => expect(s.dms[0].last_message?.id).toBe('10'))
  })
  it('retire un membre parti, et le serveur quand on le quitte', () => {
    ev('member.left', { server_id: 's1', user_id: 'bob' })
    expect(s.details.s1.members.map((m) => m.id)).toEqual(['me'])
    ev('member.left', { server_id: 's1', user_id: 'me' })
    expect(s.details.s1).toBeUndefined()
    expect(s.servers).toHaveLength(0)
  })
  it('signale une expulsion ou un bannissement avec la raison', async () => {
    const ui = await import('../../../socle/lib/ui')
    const fail = vi.spyOn(ui.notify, 'fail').mockImplementation(() => 0)
    ev('member.left', { server_id: 's1', user_id: 'me', kind: 'ban', reason: 'spam', until: null })
    expect(fail).toHaveBeenCalledWith('Tu as été banni de « Amis » : spam')
    expect(s.details.s1).toBeUndefined()
    fail.mockRestore()
  })
  it('suit l\'exclusion temporaire et le pseudo de serveur d\'un membre', () => {
    ev('member.timeout', { server_id: 's1', user_id: 'bob', until: '2099-01-01T00:00:00Z', reason: '' })
    expect(s.details.s1.members.find((m) => m.id === 'bob')?.timeout_until).toBe('2099-01-01T00:00:00Z')
    ev('member.timeout', { server_id: 's1', user_id: 'bob', until: null, reason: '' })
    expect(s.details.s1.members.find((m) => m.id === 'bob')?.timeout_until).toBeNull()
    ev('member.nickname', { server_id: 's1', user_id: 'bob', nickname: 'Bobby' })
    expect(s.details.s1.members.find((m) => m.id === 'bob')?.nickname).toBe('Bobby')
  })
  it('suit la session « Regarder ensemble » d\'un salon vocal avec le décalage d\'horloge', () => {
    const state = { rev: 1, video: 'dQw4w9WgXcQ', playing: true, pos: 0, rate: 1, at: '2026-10-28T10:00:00Z', host: 'me', host_only: false, by_id: 'me', by: 'moi', act: 'video', queue: [], ready: {} }
    ev('watch.state', { server_id: 's1', channel_id: 'v1', state, now: '2026-10-28T10:00:01Z' })
    expect(s.watch.v1.state.video).toBe('dQw4w9WgXcQ')
    expect(typeof s.watch.v1.offset).toBe('number')
    ev('watch.state', { server_id: 's1', channel_id: 'v1', state: null, now: '2026-10-28T10:00:02Z' })
    expect(s.watch.v1).toBeUndefined()
  })
  it('suit la partie Draw2Gether : état numéroté, mot privé, traits ordonnés et chat', () => {
    ;(api as unknown as Record<string, unknown>).draw = vi.fn(async () => ({ state: null, now: 0 }))
    const st = (rev: number, over: Record<string, unknown> = {}) => ({ rev, server_id: 's1', host: 'bob', phase: 'drawing', settings: {}, players: [], round: 1, drawer: 'bob', deadline: 90_000, mask: '____', word_len: 4, reveal: null, reason: '', draw_seq: 3, reports: 0, skip_votes: 0, winners: [], ...over })
    ev('draw.state', { server_id: 's1', channel_id: 'v1', state: st(2), now: Date.now() })
    expect(draw.games.v1.state.mask).toBe('____')
    ev('draw.state', { server_id: 's1', channel_id: 'v1', state: st(1, { mask: 'ancien' }), now: Date.now() })
    expect(draw.games.v1.state.mask).toBe('____')
    ev('draw.private', { server_id: 's1', channel_id: 'v1', rev: 2, word: 'chat' })
    expect(draw.games.v1.me.word).toBe('chat')
    const trait = { op: 'stroke', id: 'a', tool: 'pen', color: '#101010', size: 4, pts: [[0.1, 0.1]] }
    ev('draw.ops', { server_id: 's1', channel_id: 'v1', seq: 4, ops: [trait] })
    ev('draw.ops', { server_id: 's1', channel_id: 'v1', seq: 4, ops: [trait] })
    ev('draw.ops', { server_id: 's1', channel_id: 'v1', seq: 5, ops: [{ ...trait, pts: [[0.2, 0.2]] }] })
    expect(draw.games.v1.strokes[0].pts).toEqual([[0.1, 0.1], [0.2, 0.2]])
    expect(draw.games.v1.seq).toBe(5)
    ev('draw.ops', { server_id: 's1', channel_id: 'v1', seq: 6, ops: [{ op: 'undo' }] })
    expect(draw.games.v1.strokes).toEqual([])
    ev('draw.chat', { server_id: 's1', channel_id: 'v1', kind: 'guess', from: 'bob', pseudo: 'bob', text: 'chien', at: 1 })
    expect(draw.games.v1.chat).toHaveLength(1)
    ev('draw.state', { server_id: 's1', channel_id: 'v1', state: st(3, { phase: 'turn_end', reveal: 'chat' }), now: Date.now() })
    expect(draw.games.v1.me).toEqual({})
    ev('draw.state', { server_id: 's1', channel_id: 'v1', state: null, now: 0 })
    expect(draw.games.v1).toBeUndefined()
  })
  it('affiche le morceau écouté par les personnes d\'un salon vocal en session Music2gether', () => {
    const meta = { title: 'Titre', artist: 'Artiste', album: 'Album', duration: 180, cover: '/music/cover/dQw4w9WgXcQ' }
    const state = { rev: 1, video: 'dQw4w9WgXcQ', playing: true, pos: 0, rate: 1, at: '2026-10-28T10:00:00Z', host: 'me', host_only: false, by_id: 'me', by: 'moi', act: 'video', queue: [], ready: {}, meta, repeat: '', history: [] }
    s.voice.v9 = [{ user_id: 'bob', pseudo: 'Bob' }]
    expect(s.listeningOf('bob')).toBe('')
    ev('music.state', { server_id: 's1', channel_id: 'v9', state, now: '2026-10-28T10:00:01Z' })
    expect(s.listeningOf('bob')).toBe('Titre – Artiste')
    expect(s.listeningOf('alice')).toBe('')
    ev('music.state', { server_id: 's1', channel_id: 'v9', state: null, now: '2026-10-28T10:00:02Z' })
    expect(s.listeningOf('bob')).toBe('')
    expect(s.watch.v9).toBeUndefined() // séparée de « Regarder ensemble »
  })
  it('suit la séance d\'un salon cinéma, séparée de « Regarder ensemble »', () => {
    const state = (rev: number, playing: boolean) => ({ rev, provider: 'film', video: 'e1', playing, pos: 120, rate: 1, at: '2026-10-28T10:00:00Z', host: 'me', host_only: true, by_id: 'me', by: 'moi', act: 'seek', queue: [], ready: {}, meta: { title: 'Film', artist: '', album: '', duration: 3000, cover: '' }, repeat: '', history: [] })
    ev('cinema.state', { server_id: 's1', channel_id: 'c1', state: state(3, true), now: '2026-10-28T10:00:01Z' })
    expect(s.cinema.c1.state.pos).toBe(120)
    expect(s.watch.c1).toBeUndefined()
    ev('cinema.state', { server_id: 's1', channel_id: 'c1', state: state(2, false), now: '2026-10-28T10:00:02Z' })
    expect(s.cinema.c1.state.playing).toBe(true)
    ev('channel.deleted', { server_id: 's1', id: 'c1' })
    expect(s.cinema.c1).toBeUndefined()
    ev('cinema.state', { server_id: 's1', channel_id: 'c1', state: state(4, true), now: '2026-10-28T10:00:03Z' })
    ev('cinema.state', { server_id: 's1', channel_id: 'c1', state: null, now: '2026-10-28T10:00:04Z' })
    expect(s.cinema.c1).toBeUndefined()
  })
  it('un salon cinéma est un salon vocal', () => {
    expect(['text', 'voice', 'videos', 'music', 'cinema'].filter((k) => isVoiceKind(k as ChannelKind))).toEqual(['voice', 'cinema'])
  })
  it('ignore un état de « Regarder ensemble » plus ancien que celui déjà reçu', () => {
    const state = (rev: number, playing: boolean) => ({ rev, video: 'dQw4w9WgXcQ', playing, pos: 0, rate: 1, at: '2026-10-28T10:00:00Z', host: 'me', host_only: false, by_id: 'me', by: 'moi', act: 'pause', queue: [], ready: {} })
    ev('watch.state', { server_id: 's1', channel_id: 'v2', state: state(6, false), now: '2026-10-28T10:00:01Z' })
    ev('watch.state', { server_id: 's1', channel_id: 'v2', state: state(5, true), now: '2026-10-28T10:00:02Z' })
    expect(s.watch.v2.state.playing).toBe(false)
    delete s.watch.v2
  })
  it('recharge un salon « Vidéos » ouvert quand il change, et ignore les autres', async () => {
    const load = vi.mocked(api.videos)
    load.mockClear()
    ev('videos.changed', { server_id: 's1', channel_id: 'x1' })
    expect(load).not.toHaveBeenCalled()
    await videos.load('x1')
    load.mockClear()
    ev('videos.changed', { server_id: 's1', channel_id: 'x1' })
    expect(load).toHaveBeenCalledWith('x1')
    await videos.load('x1')
    ev('channel.deleted', { server_id: 's1', id: 'x1' })
    expect(videos.boards.x1).toBeUndefined()
  })
  it('retire les messages supprimés en masse', () => {
    ev('message.created', msg({ id: '1' }))
    ev('message.created', msg({ id: '2' }))
    ev('message.created', msg({ id: '3' }))
    ev('messages.deleted', { channel_id: 'c1', ids: ['1', '3'] })
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['2'])
  })
  it('rejoint le salon cible quand un modérateur déplace le membre, seulement s\'il y était', () => {
    const move = vi.spyOn(voice, 'move').mockResolvedValue()
    voice.channelId = 'v1'
    ev('voice.moved', { server_id: 's1', from: 'v1', to: 'v2' })
    expect(move).toHaveBeenCalledWith('v2')
    move.mockClear()
    voice.channelId = 'autre'
    ev('voice.moved', { server_id: 's1', from: 'v1', to: 'v2' })
    expect(move).not.toHaveBeenCalled()
    voice.channelId = null
    voice.dropped = { id: 'v1', at: Date.now() }
    ev('voice.moved', { server_id: 's1', from: 'v1', to: 'v2', by: 'Modo', to_name: 'Salon 2' })
    expect(move).toHaveBeenCalledWith('v2')
    voice.dropped = null
    voice.channelId = null
    move.mockRestore()
  })
  it('affiche le salon cible quand le membre déplacé regardait l\'ancien salon vocal, et pas sinon', () => {
    const move = vi.spyOn(voice, 'move').mockResolvedValue()
    voice.channelId = 'v1'
    location.hash = '#/s/s1/v1'
    router.current = parseHash(location.hash)
    ev('voice.moved', { server_id: 's1', from: 'v1', to: 'v2', by: 'Modo', to_name: 'Salon 2' })
    expect(location.hash).toBe('#/s/s1/v2')
    voice.channelId = 'v2'
    location.hash = '#/s/s1/c1'
    router.current = parseHash(location.hash)
    ev('voice.moved', { server_id: 's1', from: 'v2', to: 'v1', by: 'Modo', to_name: 'Salon 1' })
    expect(location.hash).toBe('#/s/s1/c1')
    voice.channelId = null
    move.mockRestore()
  })
  it('gère les salons', () => {
    ev('channel.created', { server_id: 's1', channel: { id: 'c9', name: 'nouveau', kind: 'text', position: 3 } })
    ev('channel.updated', { server_id: 's1', id: 'c9', name: 'renommé' })
    expect(s.details.s1.channels.find((c) => c.id === 'c9')?.name).toBe('renommé')
    ev('channel.deleted', { server_id: 's1', id: 'c9' })
    expect(s.details.s1.channels.some((c) => c.id === 'c9')).toBe(false)
  })
  it('place un salon créé après celui demandé et ignore un doublon', () => {
    ev('channel.created', { server_id: 's1', channel: { id: 'c2', name: 'deux', kind: 'text', position: 2 } })
    ev('channel.created', { server_id: 's1', channel: { id: 'c3', name: 'trois', kind: 'text', position: 3 }, after: 'c1' })
    ev('channel.created', { server_id: 's1', channel: { id: 'c3', name: 'trois', kind: 'text', position: 3 }, after: 'c1' })
    expect(s.details.s1.channels.map((c) => c.id)).toEqual(['c1', 'c3', 'c2'])
  })
  it('valide le nom d\'un salon en direct', () => {
    const existing = [{ name: 'Général', kind: 'text' as const }, { name: 'jeux', kind: 'voice' as const }]
    expect(channelNameError('', 'text', existing)).toMatch(/nom/)
    expect(channelNameError('   ', 'text', existing)).toMatch(/nom/)
    expect(channelNameError('x'.repeat(61), 'text', existing)).toMatch(/60/)
    expect(channelNameError('x'.repeat(60), 'text', existing)).toBe('')
    expect(channelNameError('a\u0007b', 'text', existing)).toMatch(/non autorisé/)
    expect(channelNameError(' général ', 'text', existing)).toMatch(/déjà/)
    expect(channelNameError('jeux', 'text', existing)).toBe('')
    expect(channelNameError('jeux', 'voice', existing)).toMatch(/déjà/)
  })
  it('réordonne les salons et suit la couleur de bannière', () => {
    ev('channel.created', { server_id: 's1', channel: { id: 'c8', name: 'huit', kind: 'text', position: 3 } })
    const texts = s.details.s1.channels.filter((c) => c.kind === 'text').map((c) => c.id).reverse()
    ev('channel.reordered', { server_id: 's1', kind: 'text', ids: texts })
    expect(s.details.s1.channels.filter((c) => c.kind === 'text').map((c) => c.id)).toEqual(texts)
    ev('banner.updated', { user_id: 'bob', color: '#aa00ff' })
    expect(s.details.s1.members.find((m) => m.id === 'bob')?.banner_color).toBe('#aa00ff')
    expect(s.banners.bob).toBe('#aa00ff')
    ev('banner.updated', { user_id: 'zoe', color: '#00aa00' })
    expect(s.banners.zoe).toBe('#00aa00')
    ev('banner.updated', { user_id: 'bob', color: '' })
    expect(s.banners.bob).toBeUndefined()
  })
  it('suit les participants du vocal', () => {
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true })
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true })
    expect(s.voice.v1).toHaveLength(1)
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: false })
    expect(s.voice.v1).toHaveLength(0)
  })
  it('recharge le vocal à la première ouverture du temps réel : un départ émis pendant le chargement est rattrapé', async () => {
    ev('voice.state', { server_id: 's1', channel_id: 'v1', user_id: 'me', pseudo: 'moi', joined: true })
    Object.assign(api, { serverVoice: vi.fn(async () => ({ v1: [] })), serverWatch: vi.fn(async () => ({})) })
    s.startRealtime()
    tempsReel.options?.onOpened?.()
    await vi.waitFor(() => expect(s.voice.v1).toEqual([]))
    expect(api.serverVoice).toHaveBeenCalledWith('s1')
    s.stopRealtime()
  })
  it.each([true, false])('garde les messages plus anciens relus pendant que le temps réel s’ouvre (ouvert avant la première page : %s)', async (avant) => {
    const attendues: ((m: Message[]) => void)[] = []
    vi.mocked(api.channelMessages).mockImplementation((_, __, ___, apres) => apres
      ? Promise.resolve({ messages: ['5', '6', '9'].map((id) => msg({ id })), has_more: false })
      : new Promise((ok) => attendues.push((messages) => ok({ messages, has_more: true }))))
    s.convs = {}
    const ouverture = s.open('c:c1')
    s.startRealtime()
    if (avant) tempsReel.options?.onOpened?.()
    await vi.waitFor(() => expect(attendues).toHaveLength(1))
    attendues[0]([msg({ id: '9' })])
    await ouverture
    if (!avant) tempsReel.options?.onOpened?.()
    await vi.waitFor(() => expect(attendues).toHaveLength(2))
    expect(await s.loadFrom('c:c1', '5')).toBe(true)
    attendues[1](['9', '10'].map((id) => msg({ id })))
    await vi.waitFor(() => expect(s.convs['c:c1'].messages.at(-1)?.id).toBe('10'))
    expect(s.convs['c:c1'].messages.map((m) => m.id)).toEqual(['5', '6', '9', '10'])
    s.stopRealtime()
  })
  it('retient l\'heure d\'arrivée et en déduit la durée de présence du salon', () => {
    expect(oldestSince(s.voice.v1)).toBeNull()
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true, at: '2026-10-21T10:00:10Z' })
    ev('voice.state', { channel_id: 'v1', user_id: 'me', pseudo: 'moi', joined: true, at: '2026-10-21T10:00:30Z' })
    expect(oldestSince(s.voice.v1)).toBe(Date.parse('2026-10-21T10:00:10Z'))
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: false })
    expect(oldestSince(s.voice.v1)).toBe(Date.parse('2026-10-21T10:00:30Z'))
    ev('voice.state', { channel_id: 'v1', user_id: 'me', pseudo: 'moi', joined: false })
    expect(oldestSince(s.voice.v1)).toBeNull()
    expect(oldestSince([{}])).toBeNull()
  })
  it('met en forme les durées', () => {
    expect([59 * 60, 3725 * 2].map(formatVoiceTotal)).toEqual(['59 min', '2 h 04'])
  })
  it('calcule le temps vocal du profil : cumulé, en cours, sans historique', () => {
    expect(voiceTimes(undefined, 0, null, 1000)).toEqual({ total: 0, current: null })
    expect(voiceTimes(600, 0, null, 99000)).toEqual({ total: 600, current: null })
    expect(voiceTimes(600, 10000, 5000, 70000)).toEqual({ total: 660, current: 65 })
    expect(voiceTimes(600, 0, 5000, 65000)).toEqual({ total: 660, current: 60 })
  })
  it('retrouve l\'arrivée d\'un membre dans le vocal d\'un serveur', () => {
    s.details.s1 = { server: { id: 's1' }, channels: [{ id: 'v1', kind: 'voice' }], members: [] } as never
    expect(s.voiceSinceOf('s1', 'bob')).toBeNull()
    ev('voice.state', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true, at: '2026-10-21T10:00:10Z' })
    expect(s.voiceSinceOf('s1', 'bob')).toBe(Date.parse('2026-10-21T10:00:10Z'))
    expect(s.voiceSinceOf('s1', 'eve')).toBeNull()
  })
  it('suit les partages d\'écran et de caméra', () => {
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true })
    ev('voice.share', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', source: 'screen', on: true })
    expect(s.voice.v1[0].screen).toBe(true)
    ev('voice.share', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', source: 'screen', on: false })
    expect(s.voice.v1[0].screen).toBe(false)
  })
  it("retire l'icône caméra à la coupure et la remet à la réactivation", () => {
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true })
    ev('voice.share', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', source: 'camera', on: true })
    expect(s.voice.v1[0].camera).toBe(true)
    ev('voice.share', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', source: 'camera', on: false })
    expect(s.voice.v1[0].camera).toBe(false)
    ev('voice.share', { server_id: 's1', channel_id: 'v1', user_id: 'bob', pseudo: 'bob', source: 'camera', on: true })
    expect(s.voice.v1[0].camera).toBe(true)
  })
  it('affiche la coupure du micro ou du son posée par le créateur, pour tous', () => {
    ev('voice.state', { channel_id: 'v1', user_id: 'bob', pseudo: 'bob', joined: true })
    ev('voice.mod', { server_id: 's1', channel_id: 'v1', user_id: 'bob', mic_off: true, sound_off: false })
    expect(s.voice.v1[0]).toMatchObject({ mic_off: true, sound_off: false })
    ev('voice.mod', { server_id: 's1', channel_id: 'v1', user_id: 'bob', mic_off: false, sound_off: false })
    expect(s.voice.v1[0]).toMatchObject({ mic_off: false, sound_off: false })
  })
  it('supprime un serveur et ses conversations', () => {
    ev('server.deleted', { id: 's1' })
    expect(s.servers).toHaveLength(0)
    expect(s.convs['c:c1']).toBeUndefined()
  })
})

describe('mentions', () => {
  it('compte les mentions par conversation et les efface à l\'ouverture', async () => {
    ev('mention', msg({ id: '7', mentions: ['me'] }))
    ev('mention', msg({ id: '7', mentions: ['me'] })) // doublon ignoré
    expect(s.mentionCount('c:c1')).toBe(1)
    expect(s.serverMentionCount('s1')).toBe(1)
    expect(s.totalNotifs).toBe(1)
    await s.open('c:c1')
    expect(s.mentionCount('c:c1')).toBe(0)
  })
  it('ne compte pas une mention de groupe quand le serveur est ignoré', () => {
    ev('mention', { ...msg({ id: '8', mentions: ['me'] }), group_mention: true })
    expect(s.mentionCount('c:c1')).toBe(1)
    s.notifySettings.ignore_group = ['s1']
    expect(s.mentionCount('c:c1')).toBe(0)
    expect(s.serverMentionCount('s1')).toBe(0)
    expect(s.totalNotifs).toBe(0)
    s.notifySettings.ignore_group = []
  })
  it('liste les pseudos d\'un salon pour l\'autocomplétion', () => {
    expect(s.pseudosOf('c:c1').sort()).toEqual(['bob', 'moi'])
    expect(s.pseudosOf(null)).toEqual([])
  })
})

describe('photo de profil par serveur', () => {
  it('suit la photo propre au serveur sans toucher aux autres serveurs', () => {
    ev('server_avatar.updated', { server_id: 's1', user_id: 'bob', version: 2 })
    expect(avatars.serverVersion('bob', 's1')).toBe(2)
    expect(avatars.serverVersion('bob', 's2')).toBe(0)
    expect(avatars.serverVersion('bob')).toBe(0)
  })
  it('retombe sur la photo globale quand la photo du serveur est retirée', () => {
    ev('avatar.updated', { user_id: 'carl', version: 1 })
    ev('server_avatar.updated', { server_id: 's1', user_id: 'carl', version: 1 })
    ev('server_avatar.updated', { server_id: 's1', user_id: 'carl', version: 0 })
    expect(avatars.serverVersion('carl', 's1')).toBe(0)
    expect(avatars.src('carl', 's1')).toBe(avatars.src('carl'))
  })
  it('recharge l\'image à chaque nouvelle version, sous une adresse propre à la version', async () => {
    const avatarBlob = vi.fn(async () => new Blob(['x']))
    Object.assign(api, { avatarBlob })
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: (b: Blob) => `blob:${avatarBlob.mock.calls.length}:${b.size}` }))
    ev('avatar.updated', { user_id: 'dora', version: 1 })
    avatars.ensure('dora')
    await vi.waitFor(() => expect(avatars.src('dora')).not.toBe(''))
    const avant = avatars.src('dora')
    ev('avatar.updated', { user_id: 'dora', version: 2 })
    avatars.ensure('dora')
    await vi.waitFor(() => expect(avatars.src('dora')).not.toBe(''))
    expect(avatars.src('dora')).not.toBe(avant)
    ev('server_avatar.updated', { server_id: 's1', user_id: 'dora', version: 5 })
    avatars.ensure('dora', 's1')
    await vi.waitFor(() => expect(avatarBlob).toHaveBeenCalledTimes(3))
    expect(avatarBlob.mock.calls).toEqual([['dora', 1, undefined], ['dora', 2, undefined], ['dora', 5, 's1']])
    vi.unstubAllGlobals()
  })
})

describe('compte bot', () => {
  it('repère le compte Estompe par son identifiant, pas par son pseudo', () => {
    expect(isBot(BOT_ID)).toBe(true)
    expect(isBot('u1')).toBe(false)
  })
})

describe('icône de serveur', () => {
  it('suit la version de l\'icône dans la liste et le détail, et la retire à 0', () => {
    ev('server_icon.updated', { id: 's1', version: 3 })
    expect(s.servers[0].icon_version).toBe(3)
    expect(s.details.s1.server.icon_version).toBe(3)
    ev('server_icon.updated', { id: 's1', version: 0 })
    expect(s.servers[0].icon_version).toBe(0)
  })
})

describe('rôles et permissions', () => {
  const role = (o: object) => ({ id: 'r1', name: 'Modérateur', color: '', icon: '', position: 1, hoist: false, permissions: [], is_default: false, ...o })
  it('lit les permissions du salon, à défaut celles du serveur', () => {
    s.details.s1.permissions = ['send_messages', 'create_invites']
    s.details.s1.channels[0].permissions = ['send_messages']
    expect(s.can('s1', 'send_messages', 'c1')).toBe(true)
    expect(s.can('s1', 'create_invites', 'c1')).toBe(false)
    expect(s.can('s1', 'create_invites')).toBe(true)
    expect(s.canConv('c:c1', 'create_polls')).toBe(false)
    expect(s.canConv('d:x', 'create_polls')).toBe(true)
  })
  it('ne propose les mentions de groupe qu\'avec la permission', () => {
    s.details.s1.roles = [role({}), role({ id: 'e', name: '@tout le monde', is_default: true })]
    s.details.s1.channels[0].permissions = []
    expect(s.groupMentionsOf('c:c1')).toEqual(expect.arrayContaining(['everyone', 'here', 'tous', 'présents', 'Modérateur']))
    expect(s.groupSuggestionsOf('c:c1')).toEqual([])
    s.details.s1.channels[0].permissions = ['mention_everyone']
    expect(s.groupSuggestionsOf('c:c1')).toEqual(['tous', 'présents', 'Modérateur'])
  })
  it('retire un salon devenu invisible au rechargement du serveur', async () => {
    s.details.s1.channels.push({ id: 'c2', name: 'secret', kind: 'text', position: 2 })
    s.convs['c:c2'] = { messages: [], hasMore: false, loading: false, loaded: true }
    s.unread['c:c2'] = 3
    ev('roles.updated', { server_id: 's1' })
    await vi.waitFor(() => expect(s.details.s1.channels.map((c) => c.id)).toEqual(['c1']))
    expect(s.convs['c:c2']).toBeUndefined()
    expect(s.unread['c:c2']).toBeUndefined()
    expect(s.convs['c:c1']).toBeDefined()
  })
  it('charge les présents d\'un salon vocal devenu visible au rechargement du serveur', async () => {
    const det = await api.server('s1')
    vi.spyOn(api, 'server').mockResolvedValueOnce({ ...det, channels: [...det.channels, { id: 'v9', name: 'privé', kind: 'voice', position: 9 }] })
    const presents = vi.spyOn(s, 'refreshVoice').mockResolvedValue()
    ev('roles.updated', { server_id: 's1' })
    await vi.waitFor(() => expect(presents).toHaveBeenCalledWith('s1'))
    presents.mockClear()
    ev('roles.updated', { server_id: 's1' })
    await vi.waitFor(() => expect(s.details.s1.channels.some((c) => c.id === 'v9')).toBe(false))
    expect(presents).not.toHaveBeenCalled()
    presents.mockRestore()
  })
  it('recharge le serveur quand ses rôles changent, sans reconnexion', async () => {
    ev('roles.updated', { server_id: 's1' })
    await vi.waitFor(() => expect(s.details.s1.permissions).toEqual(['view_channel']))
    expect(s.details.s1.channels[0].permissions).toEqual(['view_channel'])
  })
})

describe('démarrage sans réseau avec des feuilles de route gardées (Voyages, C11)', () => {
  afterEach(() => { localStorage.clear(); history.replaceState(null, '', '#/') })

  it('ouvre la vue hors ligne sur les voyages, ou garde l’adresse d’une feuille', async () => {
    Object.assign(api, { me: vi.fn(async () => { throw new TypeError('Failed to fetch') }) })
    history.replaceState(null, '', '#/')
    await s.boot()
    expect(s.phase).toBe('offline')
    expect(location.hash).toBe('#/')
    localStorage.setItem('estompe-voyages-index', JSON.stringify({ compte: 'me', voyages: [{ id: 'v1', titre: 'Lyon → Biarritz', garde_at: '2026-06-12T17:00:00Z' }] }))
    await s.boot()
    expect(s.phase).toBe('offline')
    expect(location.hash).toBe('#/voyages')
    history.replaceState(null, '', '#/voyages/v/v1/feuille')
    await s.boot()
    expect(s.phase).toBe('offline')
    expect(location.hash).toBe('#/voyages/v/v1/feuille')
  })

  it('reste sur la vue hors ligne pendant une reconnexion qui échoue, sans changer d’adresse', async () => {
    let echouer = (_: Error) => {}
    const me = vi.fn(async () => { throw new TypeError('Failed to fetch') })
    Object.assign(api, { me })
    await s.boot()
    history.replaceState(null, '', '#/espace/ia')
    me.mockImplementation(() => new Promise((_, ko) => { echouer = ko }))
    me.mockClear()
    const essai = s.reconnecter()
    void s.reconnecter()
    expect(s.phase).toBe('offline')
    expect(s.reconnexion).toBe(true)
    expect(me).toHaveBeenCalledTimes(1)
    echouer(new ApiError(0, 'timeout', 'Le serveur ne répond pas.'))
    await essai
    expect(s.phase).toBe('offline')
    expect(s.reconnexion).toBe(false)
    expect(location.hash).toBe('#/espace/ia')
  })

  it('montre l’erreur quand le serveur répond mal', async () => {
    Object.assign(api, { me: vi.fn(async () => { throw Object.assign(new ApiError(500, 'http_500', 'Erreur interne'), { status: 500 }) }) })
    await s.boot()
    expect(s.phase).toBe('panne')
  })
})

describe('noms et personnes', () => {
  const autour = () => {
    s.meId = 'me'
    s.servers = [{ id: 's1', name: 'Amis', owner_id: 'me', icon_version: 0 }, { id: 's2', name: 'Travail', owner_id: 'me', icon_version: 0 }]
    s.details = {
      s1: { server: s.servers[0], channels: [], members: [{ id: 'me', pseudo: 'moi', online: true }, { id: 'zoe', pseudo: 'zoe', nickname: 'Zoé Martin', sub: 'kc-zoe', online: false }, { id: 'bob', pseudo: 'bob', online: false }, { id: BOT_ID, pseudo: 'Plbls', online: true }] },
      s2: { server: s.servers[1], channels: [], members: [{ id: 'me', pseudo: 'moi', online: true }, { id: 'zoe', pseudo: 'zoe', nickname: 'Z. Martin', sub: 'kc-zoe', online: false }] },
    } as unknown as typeof s.details
    s.dms = [{ id: 'd1', other: { id: 'bob', pseudo: 'bob' } }] as unknown as typeof s.dms
  }
  it('donne le surnom du serveur affiché, et un surnom connu ailleurs', () => {
    autour()
    expect(s.nomDe('zoe', 'zoe', 's2')).toBe('Z. Martin')
    expect(s.nomDe('zoe', 'zoe')).toBe('Zoé Martin')
    expect(s.nomDe('bob', 'bob', 's2')).toBe('bob')
    expect(s.nomDe('inconnu', 'pseudo')).toBe('pseudo')
    expect(s.nomDuPseudo('d:d1', 'BOB')).toBe('bob')
  })
  it('retrouve la personne derrière un compte des autres services', () => {
    autour()
    expect(s.nomDuCompte('kc-zoe', 'Zoé M. (compte)')).toBe('Zoé Martin')
    expect(s.nomDuCompte('kc-autre', 'Quelqu’un')).toBe('Quelqu’un')
    expect(s.nomDuCompte(null, 'Quelqu’un')).toBe('Quelqu’un')
  })
  it('propose les contacts d’abord, une seule fois chacun, sans moi ni le bot', () => {
    autour()
    expect(s.gens.map((g) => [g.id, g.nom, g.ecrit])).toEqual([['bob', 'bob', true], ['zoe', 'Zoé Martin', false]])
  })
  it('crée la conversation seulement si elle n’existe pas', async () => {
    autour()
    const ouvrir = vi.fn(async () => ({ id: 'd2', other: { id: 'zoe', pseudo: 'zoe' } }))
    Object.assign(api, { openDM: ouvrir })
    expect((await s.ouvrirDm('bob')).id).toBe('d1')
    expect(ouvrir).not.toHaveBeenCalled()
    expect((await s.ouvrirDm('zoe')).id).toBe('d2')
    expect(ouvrir).toHaveBeenCalledWith('zoe')
    expect(s.dms.map((d) => d.id)).toEqual(['d2', 'd1'])
  })
})
