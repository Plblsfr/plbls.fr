import { flushSync } from 'svelte'
import { relancer } from '@plbls/ui-svelte'
import { api, ApiError, API_URL, entracteApi, entracteOn, setUnauthorizedHandler } from './api'
import type { EntracteMe } from '../sections/entracte/entracte'
import { entracte } from '../sections/entracte/entracte.svelte'
import { feuillesHorsLigne } from '../sections/escale/depot'
import { sablierApi, sablierOn, type SablierMe } from '../sections/sablier/sablier'
import { sablier } from '../sections/sablier/sablier.svelte'
import { tirelireApi, tirelireOn, type TirelireMe } from '../sections/tirelire/api'
import { tirelire } from '../sections/tirelire/tirelire.svelte'
import { griffonApi, griffonOn, type GriffonMe } from '../sections/griffon/api'
import { griffon } from '../sections/griffon/griffon.svelte'
import { escaleOn, voyagesApi } from '../sections/escale/api'
import { vigieApi, vigieOn } from '../sections/vigie/api'
import { grenierApi, grenierOn } from '../sections/grenier/api'
import { sentinelleApi, sentinelleOn } from '../sections/sentinelle/api'
import { pelliculeApi, pelliculeOn } from '../sections/pellicule/api'
import { pellicule } from '../sections/pellicule/pellicule.svelte'
import { regieApi, regieOn } from '../sections/regie/regie'
import { Realtime, coupureDifferee, wsUrl, type RealtimeEvent } from './realtime'
import { platform } from './platform'
import { prefs } from './prefs.svelte'
import { avatars, serverIcons } from '../blocks/avatars/avatars.svelte'
import { emojis } from '../blocks/emojis/emojis.svelte'
import { soundboard } from '../blocks/soundboard/soundboard.svelte'
import { nouveautes } from './nouveautes.svelte'
import { evenements } from './evenement.svelte'
import { isBot, NOM_BOT } from './format'
import { showNotification } from '../blocks/notifications/notify'
import { reproposerNotifications, setupNotifications } from '../blocks/notifications/push'
import { lastViewHref } from './lastview'
import { DEFAULT_LIMITS, mergeLimits } from './files'
import { hrefs, router } from './route.svelte'
import { voice } from '../blocks/vocal/voice.svelte'
import { suivreNePasDeranger } from './sons'
import { blockOn } from '../blocks/registry'
import { videos } from '../blocks/videos/videos.svelte'
import { draw } from '../blocks/draw2gether/draw.svelte'
import { clockOffset, stale } from '../blocks/regarder-ensemble/watch'
import { messageOf, notify } from './ui'
import { Envois, type Envoi } from './envois.svelte'
import { refusFichier, uploadAttachment } from '../blocks/videos/video'
import { ENVOI, restoreFiles, type DraftFile } from './drafts.svelte'
import { GROUPES, groupeDe, MOTS_DE_GROUPE } from './mention'
import { estServiceADemander, pseudoDuCompte } from './arrivee'
import { adminSections, autorise, rightsOf, type Right } from './admin'
import { convKeyOf, channelKey, dmKey, defaultNotifySettings, isVoiceKind } from './types'
import { sonde } from './sonde'
import { accesConnu, retenirAcces, type Service } from './services'
import type { Capacites, Me, Status, NotifySettings, PermKey, Person, Channel, Connu, ConvKey, DM, Mention, Message, MessagePage, NewPoll, Read, Server, ServerDetail, VoiceParticipant, WatchState, WatchView, SessionKind } from './types'

/** `sections` : la personne a des services sans la messagerie ; ni WebSocket ni appel aux routes de la messagerie. `panne` : la messagerie ne répond pas, les autres services restent ouverts. */
export type Phase = 'loading' | 'login' | 'denied' | 'admin' | 'activate' | 'ready' | 'sections' | 'panne' | 'offline'

export interface Conv {
  messages: Message[]
  hasMore: boolean
  loading: boolean
  loaded: boolean
  echec?: 'panne' | 'refus'
}

const PATIENCE = 10_000
const ACCUEILS = {
  movies: () => hrefs.films(), stats: () => hrefs.stats(), tirelire: () => hrefs.tirelire(), griffon: () => hrefs.griffon(),
  pellicule: () => hrefs.pellicule(), escale: () => hrefs.voyages(), regie: () => hrefs.regie(),
} satisfies Partial<Record<Service, () => string>>
const SERVICES_SEULS = Object.keys(ACCUEILS) as (keyof typeof ACCUEILS)[]
const refus = (e: unknown) => e instanceof ApiError && e.status >= 400 && e.status < 500 && e.status !== 408 && e.status !== 429

const PAGE = 50
const MAX_JUMP = 5000 // messages rechargés au plus pour atteindre un message ancien
/** Les ids de message sont des entiers 64 bits en texte : on compare la longueur puis les caractères. */
export const idAfter = (a: string, b: string) => a.length > b.length || (a.length === b.length && a > b)
const emptyConv = (): Conv => ({ messages: [], hasMore: false, loading: false, loaded: false })

/** État de l'application. Tout ce que le serveur pousse (WebSocket) passe par handleEvent. */
export class AppStore {
  phase = $state<Phase>('loading')
  compte = $state.raw({ sub: '', nom: '' })
  reconnexion = $state(false)
  meId = $state('')
  /** Taille maximale d'une vidéo en octets, annoncée par le serveur (`GET /me`). */
  limits = $state(DEFAULT_LIMITS)
  /** Transcription des messages vocaux (EST-158) : désactivée, alpha (fonctions alpha débloquées) ou pour tous. */
  transcription = $state<'' | 'alpha' | 'on'>('')
  /** Blocs actifs annoncés par le serveur ; `undefined` (ancien serveur) : tous. */
  blocks = $state<string[] | undefined>(undefined)
  on = (name: string) => blockOn(this.blocks, name)
  pseudo = $state('')
  pseudoPropose = $state('')
  sessionPerdue = $state(false)
  rights = $state<Right[]>([])
  capacites = $state.raw<Capacites | null>(null)
  isAdmin = $derived(this.rights.includes('admin'))
  vigie = $state(false)
  grenier = $state(false)
  sentinelle = $state(false)
  adminSections = $derived(adminSections([...this.rights, ...(['vigie', 'grenier', 'sentinelle'] as const).filter((s) => this[s])], this.capacites))
  adminVue = $state<string>()
  peut = (nom: string, ressource = '*') => autorise(this.capacites, `estompe:${nom}`, ressource)
  movies = $state(false)
  attentes = $state<Partial<Record<Service, true>>>({})
  pannes = $state<Partial<Record<Service, true>>>({})
  /** Salon cinéma disponible (Entracte branché côté API) ; annoncé par `GET /me`. */
  cinemaOn = $state(false)
  /** Identité et permissions annoncées par Entracte (`null` : Entracte absent, injoignable ou sans session). */
  entracteMe = $state.raw<EntracteMe | null>(null)
  sablierMe = $state.raw<SablierMe | null>(null)
  stats = $state(false)
  tirelireMe = $state.raw<TirelireMe | null>(null)
  tirelire = $state(false)
  griffonMe = $state.raw<GriffonMe | null>(null)
  griffon = $state(false)
  escale = $state(false)
  pellicule = $state(false)
  /** Administration des médias ouverte (`regie:admin` annoncé par Régie). */
  regie = $state(false)
  servers = $state<Server[]>([])
  details = $state<Record<string, ServerDetail>>({})
  dms = $state<DM[]>([])
  annuaire = $derived.by(() => {
    const gens = new Map<string, Connu>()
    const ajouter = (p: Person): Connu => {
      const c = gens.get(p.id) ?? { id: p.id, pseudo: p.pseudo, surnoms: {} }
      c.sub ??= p.sub
      gens.set(p.id, c)
      return c
    }
    for (const d of this.dms) ajouter(d.other)
    for (const [sid, det] of Object.entries(this.details)) for (const m of det.members) {
      const c = ajouter(m)
      c.serveur ??= det.server.name
      if (m.nickname) c.surnoms[sid] = m.nickname
    }
    return gens
  })
  private parSub = $derived(new Map([...this.annuaire.values()].filter((c) => c.sub).map((c) => [c.sub!, c])))
  convs = $state<Record<ConvKey, Conv>>({})
  online = $state<Record<string, true>>({})
  voice = $state<Record<string, VoiceParticipant[]>>({})
  /** Sessions « Regarder ensemble » par salon vocal, avec le décalage (ms) entre l'horloge du serveur et la nôtre. */
  watch = $state<Record<string, { state: WatchState; offset: number }>>({})
  /** Sessions Music2gether, séparées de `watch` (EST-168). */
  music = $state<Record<string, { state: WatchState; offset: number }>>({})
  cinema = $state<Record<string, { state: WatchState; offset: number }>>({})
  /** État des salons musique (file, morceau en cours), par id de salon. */
  /** Secondes passées en vocal par membre, par serveur. */
  voiceStats = $state<Record<string, Record<string, number>>>({})
  /** Heure (ms) du dernier relevé de `voiceStats`, par serveur. */
  voiceStatsAt = $state<Record<string, number>>({})
  mentions = $state<Mention[]>([])
  /** Conversations avec des messages arrivés pendant qu'elles n'étaient pas ouvertes (en mémoire seulement). */
  unread = $state<Record<ConvKey, number>>({})
  notifs = $state<Record<ConvKey, number>>({})
  /** Statuts choisis (« idle », « dnd ») ; absent = en ligne. */
  statuses = $state<Record<string, Status>>({})
  banners = $state<Record<string, string>>({})
  /** Jeu en cours des autres (partagé par eux) ; le sien est dans `localActivity`, connu même sans le partager. */
  activities = $state<Record<string, string>>({})
  localActivity = $state('')
  notifySettings = $state<NotifySettings>(defaultNotifySettings())
  notifyLus = $state(false)
  connection = $state<'connecting' | 'open' | 'closed'>('closed')
  /** Vrai quand le temps réel est coupé depuis plus de quelques secondes : affiche le bandeau « Reconnexion en cours… ». */
  coupure = $state(false)
  private signalerCoupure = coupureDifferee((v) => (this.coupure = v))
  /** Personnes en train d'écrire, par conversation (id → pseudo) ; entrées retirées au bout de 5 s. */
  typing = $state<Record<ConvKey, Record<string, string>>>({})
  nouveaux = $state<Record<ConvKey, { apres: string; n: number }>>({})
  private dernierLu: Record<ConvKey, string> = {}
  /** Accusés de lecture : dernier message vu par personne (id → lecture), par conversation. */
  reads = $state<Record<ConvKey, Record<string, Read>>>({})
  /** Message auquel l'utilisateur est en train de répondre. */
  reply = $state<{ key: ConvKey; message: Message } | null>(null)
  mentionDemandee = $state<{ key: ConvKey; pseudo: string } | null>(null)
  fichiersAJoindre = $state.raw<{ key: ConvKey; fichiers: File[] } | null>(null)
  /** Conversation actuellement affichée. */
  current = $state<ConvKey | null>(null)

  envois = new Envois((e) => this.poster(e), (e, erreur) => this.envoiEchoue(e, erreur), (e) => this.preparer(e))
  private clesEnvoi = new Map<string, string>()

  private rt: Realtime | null = null
  private chargements = new Map<ConvKey, { fini: Promise<void>; rejeu: (() => void)[] }>()
  private readTimers = new Map<string, ReturnType<typeof setTimeout>>()
  private typingTimers = new Map<string, ReturnType<typeof setTimeout>>()

  constructor() {
    setUnauthorizedHandler(() => {
      if (this.phase === 'ready' || this.phase === 'activate' || this.phase === 'sections' || this.phase === 'panne') this.sessionLost()
      this.stopRealtime()
    })
    if (typeof window !== 'undefined') window.addEventListener('focus', () => this.current && this.markRead(this.current))
  }

  // --- démarrage ---

  private async demanderAcces<T extends { sub: string; name?: string }>(service: Service, actif: boolean, lire: () => Promise<T>, acces: (me: T) => boolean): Promise<T | null> {
    if (!actif) { this[service] = false; return null }
    const connu = accesConnu(service)
    this.attentes[service] = true
    if (!this.pannes[service]) this[service] = connu === true
    const muet = setTimeout(() => this.signalerPanne(service), PATIENCE)
    try {
      const me = await lire()
      delete this.pannes[service]
      this[service] = acces(me)
      retenirAcces(service, me.sub, this[service])
      this.compte = { sub: me.sub, nom: me.name || this.compte.nom }
      this.sansSession = false
      return me
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) this.sansSession ??= true
      if (refus(e)) { delete this.pannes[service]; this[service] = false }
      else this.signalerPanne(service)
      return null
    } finally {
      clearTimeout(muet)
      delete this.attentes[service]
    }
  }

  private signalerPanne(service: Service) {
    this.pannes[service] = true
    this[service] = accesConnu(service) ?? (service === 'regie' || service === 'vigie' || service === 'grenier' || service === 'sentinelle' ? this.isAdmin : true)
    this.surveillerPannes()
  }

  private async loadEntracte() {
    this.entracteMe = await this.demanderAcces('movies', entracteOn(), () => entracteApi.me(), (me) => me.permissions.access)
    if (this.entracteMe && this.movies && this.phase === 'ready') void entracte.start()
  }

  private async loadSablier() {
    this.sablierMe = await this.demanderAcces('stats', sablierOn(), () => sablierApi.me(), (me) => me.permissions.access)
    if (this.sablierMe && this.stats) void sablier.chargerNonVus()
    else if (!this.stats) sablier.reinitialiser()
  }

  private async loadTirelire() {
    this.tirelireMe = await this.demanderAcces('tirelire', tirelireOn(), () => tirelireApi.me(), (me) => me.permissions.access)
    if (!this.tirelire) tirelire.reinitialiser()
  }

  private async loadGriffon() {
    this.griffonMe = await this.demanderAcces('griffon', griffonOn(), () => griffonApi.me(), (me) => me.permissions.access)
    if (!this.griffon) griffon.reinitialiser()
  }

  private async loadPellicule() {
    const moi = await this.demanderAcces('pellicule', pelliculeOn(), () => pelliculeApi.me(), (me) => me.permissions.access)
    if (moi) pellicule.moi = moi.sub
    if (!this.pellicule) pellicule.reinitialiser()
  }

  private loadEscale() { return this.demanderAcces('escale', escaleOn(), () => voyagesApi.me(), (me) => me.permissions.access) }
  private loadVigie() { return this.demanderAcces('vigie', vigieOn(), () => vigieApi.me(), (me) => me.permissions.admin) }
  private loadGrenier() { return this.demanderAcces('grenier', grenierOn(), () => grenierApi.me(), (me) => me.permissions.admin) }
  private loadSentinelle() { return this.demanderAcces('sentinelle', sentinelleOn(), () => sentinelleApi.me(), (me) => me.permissions.admin) }
  private loadRegie() { return this.demanderAcces('regie', regieOn(), () => regieApi.me(), (me) => me.permissions.admin) }

  private lectures: Record<Service, () => Promise<unknown>> = {
    movies: () => this.loadEntracte(), stats: () => this.loadSablier(), tirelire: () => this.loadTirelire(), griffon: () => this.loadGriffon(),
    pellicule: () => this.loadPellicule(), escale: () => this.loadEscale(), vigie: () => this.loadVigie(), grenier: () => this.loadGrenier(), sentinelle: () => this.loadSentinelle(), regie: () => this.loadRegie(),
  }

  private loadSections(enPanne = false) {
    const demandes = (Object.keys(this.lectures) as Service[]).filter((s) => !enPanne || this.pannes[s])
    return { tous: Promise.all(demandes.map((s) => this.lectures[s]())) }
  }

  private arreterRelance: (() => void) | null = null
  private surveillerPannes() {
    const besoin = this.phase === 'panne' || this.phase === 'offline' || Object.keys(this.pannes).length > 0
    if (besoin) this.arreterRelance ??= relancer(() => this.redemander())
    else { this.arreterRelance?.(); this.arreterRelance = null }
  }

  async redemander() {
    if (this.phase === 'panne' || this.phase === 'offline') await this.reconnecter()
    else {
      await this.loadSections(true).tous
      if ((this.phase === 'denied' && this.unServiceOuvert()) || (this.phase === 'sections' && !this.unServiceOuvert())) await this.boot()
    }
    this.surveillerPannes()
  }

  manque = (nom: string) => estServiceADemander(nom) && !{ films: this.movies, stats: this.stats, tirelire: this.tirelire, griffon: this.griffon, pellicule: this.pellicule, voyages: this.escale }[nom]
  rechargerServices = () => this.loadSections().tous

  private unServiceOuvert(deconnecte = false) {
    return SERVICES_SEULS.some((s) => this[s] && (!this.pannes[s] || (!deconnecte && accesConnu(s))))
  }

  private openSectionsOnly() {
    this.stopRealtime()
    const ouverts = SERVICES_SEULS.filter((s) => this[s])
    if (router.current.name === 'home' && ouverts.length === 1) router.remplacer(ACCUEILS[ouverts[0]]())
    this.phase = 'sections'
    if (this.movies) void entracte.start()
  }

  async reconnecter() {
    if (this.reconnexion) return
    this.reconnexion = true
    try { await this.boot() } finally { this.reconnexion = false }
  }

  private tourDemarrage = 0
  private sansSession: boolean | null = null

  async boot() {
    const tour = ++this.tourDemarrage
    this.sansSession = null
    const perime = () => tour !== this.tourDemarrage
    if (!this.reconnexion) this.phase = 'loading'
    const services = this.loadSections(this.reconnexion)
    const lent = setTimeout(() => { if (!perime() && this.phase === 'loading' && this.unServiceRepond()) this.ouvrirEnPanne() }, PATIENCE)
    const sansMessagerie = async (deconnecte = false) => {
      await Promise.race([services.tous, new Promise((r) => setTimeout(r, PATIENCE))])
      if (!this.unServiceOuvert(deconnecte)) return false
      this.openSectionsOnly()
      return true
    }
    try {
      let me: Me
      try { me = await api.me() } catch (e) {
        if (perime() || (refus(e) && await sansMessagerie(e instanceof ApiError && e.status === 401))) return
        throw e
      }
      if (perime()) return
      this.sessionPerdue = false
      this.pseudoPropose = pseudoDuCompte(me)
      this.rights = rightsOf(me)
      this.capacites = me.capabilities ?? null
      if (!me.allowed) {
        if (await sansMessagerie()) return
        if (!this.adminSections.length) await services.tous
        this.phase = this.adminSections.length ? 'admin' : 'denied'
        return
      }
      if (!me.activated) {
        this.phase = 'activate'
        return
      }
      this.meId = me.id!
      this.pseudo = me.pseudo!
      this.applyMe(me)
      this.envois.restaurer(this.meId)
      await this.loadAll()
      if (perime()) return
      const fromNotification = platform.openFromNotification()
      if (fromNotification) router.relire() // hashchange est asynchrone : sans cela, la dernière vue écraserait la cible
      // app mobile et PWA : on rouvre la dernière vue avant d'afficher quoi que ce soit (un lien ou une notification a priorité)
      const last = !fromNotification && this.phase === 'loading' && platform.restoresLastView() && router.current.name === 'home' ? lastViewHref(this.meId, this.servers, this.dms) : null
      if (last) router.remplacer(last)
      this.phase = 'ready'
      this.startRealtime()
      void platform.notifications.push?.refresh() // abonnement push à jour (jeton FCM, Web Push)
      void setupNotifications()
      if (this.entracteMe && this.movies) void entracte.start()
    } catch (e) {
      if (perime()) return
      if (e instanceof ApiError && e.status === 401) { this.phase = 'login'; return }
      const coupe = !(e instanceof ApiError) || e.status === 0
      if (coupe && this.phase !== 'panne') {
        await Promise.race([services.tous, new Promise((r) => setTimeout(r, 2000))])
        if (perime()) return
      }
      if (coupe && !this.unServiceRepond()) this.openOffline()
      else this.ouvrirEnPanne()
    } finally {
      clearTimeout(lent)
      if (!perime()) this.surveillerPannes()
    }
  }

  private unServiceRepond() {
    return [entracteOn() && 'movies', sablierOn() && 'stats', tirelireOn() && 'tirelire', griffonOn() && 'griffon', pelliculeOn() && 'pellicule', escaleOn() && 'escale', vigieOn() && 'vigie', grenierOn() && 'grenier', sentinelleOn() && 'sentinelle', regieOn() && 'regie']
      .some((s) => s && !this.attentes[s as Service] && !this.pannes[s as Service])
  }

  private ouvrirEnPanne() {
    this.stopRealtime()
    this.phase = this.sansSession ? 'login' : 'panne'
    this.surveillerPannes()
  }

  private openOffline() {
    if (this.phase === 'offline') return
    this.phase = 'offline'
    if (feuillesHorsLigne().length && !location.hash.startsWith('#/voyages/')) {
      const cible = hrefs.voyages()
      router.remplacer(cible)
    }
  }

  private applyMe(me: Me) {
    this.rights = rightsOf(me)
    this.capacites = me.capabilities ?? null
    for (const s of ['regie', 'vigie', 'grenier', 'sentinelle'] as const) if (this.pannes[s]) this.signalerPanne(s)
    if (!me.allowed || !me.activated) return
    this.limits = mergeLimits(DEFAULT_LIMITS, { ...(me.max_video_size ? { video: me.max_video_size } : {}), ...me.limits })
    this.transcription = me.transcription ?? ''
    this.blocks = me.blocks
    this.cinemaOn = me.cinema === true
  }

  async activate(pseudo: string) {
    await api.activate(pseudo.trim())
    await this.boot()
  }

  async loadAll() {
    const [servers, dms, mentions, unread] = await Promise.all([api.servers(), api.dms(), api.notifications(), api.unread()])
    this.servers = servers
    this.dms = dms
    for (const d of dms) if (d.online) this.online[d.other.id] = true
    this.mentions = mentions
    // Non lus conservés côté serveur ; la conversation affichée est considérée comme lue.
    this.unread = Object.fromEntries([...unread.channels.map((id) => [channelKey(id), unread.counts[id] ?? 1] as const), ...unread.dms.map((id) => [dmKey(id), unread.counts[id] ?? 1] as const)].filter(([k]) => k !== this.current))
    this.notifs = Object.fromEntries([
      ...(Object.entries(this.notifs) as [ConvKey, number][]).filter(([k]) => k === this.current || this.unread[k]),
      ...(Object.entries(this.unread) as [ConvKey, number][]).filter(([k]) => k.startsWith('d:')),
    ])
    for (const id of unread.channels) if (unread.last_read?.[id]) this.dernierLu[channelKey(id)] = unread.last_read[id]
    for (const id of unread.dms) if (unread.last_read?.[id]) this.dernierLu[dmKey(id)] = unread.last_read[id]
    this.loadPeople()
    void this.loadNotifySettings()
    void emojis.load()
    if (this.on('soundboard')) void soundboard.load()
    void nouveautes.load()
    await Promise.all(servers.map((s) => this.loadServer(s.id)))
  }

  private loadPeople() {
    void avatars.load()
    api.statuses().then((s) => (this.statuses = s)).catch(() => {})
    api.banners().then((b) => (this.banners = b)).catch(() => {})
  }

  nomDe(id: string, pseudo: string, serveur?: string): string {
    if (isBot(id)) return NOM_BOT
    const c = this.annuaire.get(id)
    if (!c) return pseudo
    if (serveur && this.details[serveur]) return c.surnoms[serveur] || c.pseudo
    return Object.values(c.surnoms)[0] || c.pseudo
  }

  nomDm(id: string): string | undefined {
    const d = this.dms.find((x) => x.id === id)
    return d && this.nomDe(d.other.id, d.other.pseudo)
  }

  nomDuPseudo(key: ConvKey | null, pseudo: string): string {
    const serveur = key?.startsWith('c:') ? this.channel(key.slice(2))?.server.id : undefined
    const p = serveur ? this.details[serveur].members.find((m) => m.pseudo.toLowerCase() === pseudo.toLowerCase()) : this.dms.find((d) => `d:${d.id}` === key)?.other
    return p && p.pseudo.toLowerCase() === pseudo.toLowerCase() ? this.nomDe(p.id, p.pseudo, serveur) : ((serveur && groupeDe(pseudo)) || pseudo)
  }

  duCompte(sub: string | null | undefined): Connu | undefined {
    return sub ? this.parSub.get(sub) : undefined
  }

  nomDuCompte(sub: string | null | undefined, nom: string): string {
    const c = this.duCompte(sub)
    return c ? this.nomDe(c.id, c.pseudo) : nom
  }

  gens = $derived.by((): (Connu & { nom: string; ecrit: boolean })[] => {
    const contacts = new Set(this.dms.map((d) => d.other.id))
    const tous = [...this.annuaire.values()].filter((c) => c.id !== this.meId && !isBot(c.id)).map((c) => ({ ...c, nom: this.nomDe(c.id, c.pseudo), ecrit: contacts.has(c.id) }))
    const autres = tous.filter((c) => !c.ecrit).sort((a, b) => a.nom.localeCompare(b.nom, 'fr', { sensitivity: 'base' }))
    return [...tous.filter((c) => c.ecrit), ...autres]
  })

  async ouvrirDm(id: string): Promise<DM> {
    const deja = this.dms.find((d) => d.other.id === id)
    if (deja) return deja
    const dm = await api.openDM(this.annuaire.get(id)?.pseudo ?? '')
    this.addDm(dm)
    return dm
  }

  addDm(dm: DM) {
    if (dm.online) this.online[dm.other.id] = true
    if (this.dms.some((d) => d.id === dm.id)) return
    this.dms.unshift(dm)
    this.loadPeople()
  }

  async loadServer(id: string) {
    const d = await api.server(id)
    this.details[id] = d
    for (const m of d.members) if (m.online) this.online[m.id] = true
    this.refreshVoice(id).catch(() => {})
    void avatars.loadServer(id)
    void this.refreshVoiceStats(id)
  }

  async refreshVoiceStats(serverId: string) {
    try {
      const stats = await api.voiceStats(serverId)
      this.voiceStats[serverId] = stats
      this.voiceStatsAt[serverId] = Date.now()
    } catch { /* affichage facultatif */ }
  }

  async refreshVoice(serverId: string) {
    try {
      const v = await api.serverVoice(serverId)
      for (const [cid, ps] of Object.entries(v)) this.voice[cid] = ps
    } catch { /* vocal indisponible : la liste reste vide */ }
    const kinds: SessionKind[] = this.cinemaOn ? ['watch', 'music', 'cinema'] : ['watch', 'music']
    await Promise.all(kinds.map(async (kind) => {
      try {
        const w = await api.serverWatch(serverId, kind)
        for (const [cid, v] of Object.entries(w)) this.setWatch(cid, v, true, kind)
      } catch { /* sessions inconnues : l'indicateur apparaîtra au prochain évènement */ }
    }))
  }

  async rattraperVocal() {
    await Promise.all(this.servers.map((sv) => this.refreshVoice(sv.id)))
  }

  private derniersRecus(): Map<ConvKey, string | undefined> {
    return new Map(Object.entries(this.convs).map(([key, c]) => [key, c.messages.at(-1)?.id]))
  }

  private async rattraperMessages(derniers = this.derniersRecus()) {
    for (const key of Object.keys(this.convs)) {
      await this.chargements.get(key)?.fini.catch(() => {})
      if (this.convs[key]?.loaded) await this.rafraichir(key, derniers.get(key) ?? this.convs[key].messages.at(-1)?.id)
    }
  }

  setWatch(channelId: string, v: WatchView, fresh = false, kind: SessionKind = 'watch') {
    const sessions = this[kind]
    if (v.state && !fresh && stale(sessions[channelId]?.state, v.state)) return
    if (v.state) sessions[channelId] = { state: v.state, offset: clockOffset(v.now) }
    else delete sessions[channelId]
  }

  // --- temps réel ---

  startRealtime() {
    this.stopRealtime()
    this.rt = new Realtime({
      getTicket: async () => (await api.wsTicket()).ticket,
      url: `${wsUrl(API_URL)}?platform=${platform.id()}&v=${encodeURIComponent(__APP_VERSION__)}`,
      onEvent: (e) => this.handleEvent(e),
      onStatus: (s) => { this.connection = s; this.signalerCoupure(s) },
      onOpened: () => { void this.rattraperVocal(); this.rattraperMessages().catch(() => {}) },
      onReconnected: () => void this.resync(),
      onSessionExpired: () => void this.recheckSession(),
      onAccessRevoked: () => { this.phase = 'denied'; this.stopRealtime(); void voice.leave() },
    })
    this.rt.start()
  }

  /**
   * Le serveur ferme le WebSocket (4401) quand le justificatif de la connexion n'est plus valide : un Bearer dure
   * quelques minutes, un cookie peut aussi avoir été renouvelé. On revérifie avec le justificatif courant : si la
   * session est toujours bonne on se reconnecte, sinon retour à la connexion.
   */
  private async recheckSession() {
    try {
      this.applyMe(await api.me())
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) this.sessionLost()
      return
    }
    this.startRealtime()
    void this.resync()
  }

  /** Session perdue pour de bon : écran de connexion, et on quitte le vocal (sa connexion LiveKit survivrait au jeton). */
  private sessionLost() {
    this.sessionPerdue = true
    this.phase = 'login'
    entracte.stop()
    void voice.leave()
  }

  stopRealtime() {
    this.rt?.stop()
    this.rt = null
    this.signalerCoupure(null)
  }

  /** Après une coupure, des évènements ont pu être manqués : on recharge l'état et les conversations ouvertes. */
  async resync() {
    const derniers = this.derniersRecus()
    try {
      const [me] = await Promise.all([api.me().catch(() => null), this.loadAll()])
      if (me) this.applyMe(me)
      await this.rattraperMessages(derniers)
      for (const cid of Object.keys(videos.boards)) void videos.load(cid)
      draw.reloadAll()
      this.envois.relancerReseau()
    } catch { /* la prochaine reconnexion réessaiera */ }
  }

  handleEvent(ev: RealtimeEvent) {
    const { type, data: d } = ev
    switch (type) {
      case 'presence.snapshot':
        this.online = Object.fromEntries((d.online as string[]).map((id) => [id, true]))
        this.activities = d.activities ?? {}
        break
      case 'avatar.updated':
        avatars.update(d.user_id as string, d.version as number)
        break
      case 'server_avatar.updated':
        avatars.updateServer(d.server_id as string, d.user_id as string, d.version as number)
        break
      case 'typing':
        this.onTyping(convKeyOf(d), d.user_id, d.pseudo)
        break
      case 'read.updated':
      {
        const key = convKeyOf(d)
        ;(this.reads[key] ??= {})[d.user_id] = d
        if (d.user_id === this.meId) {
          this.dernierLu[key] = d.last_id
          this.clearLocalUnread(key)
        }
        break
      }
      case 'status.updated':
        if (d.status === 'online') delete this.statuses[d.user_id]
        else this.statuses[d.user_id] = d.status
        break
      case 'activity.updated':
        if (d.name) this.activities[d.user_id] = d.name
        else delete this.activities[d.user_id]
        break
      case 'notify_settings.updated':
        this.notifySettings = d
        this.notifyLus = true
        break
      case 'notification': // l'activité vocale de son propre salon s'affiche déjà sous les yeux
        if (d.msg && d.conv && !(d.conv === this.current && document.hasFocus())) this.notifs[d.conv as ConvKey] = (this.notifs[d.conv as ConvKey] ?? 0) + 1
        if (!(d.kind === 'voice' && d.conv === channelKey(voice.channelId ?? ''))) showNotification(d, d.conv === this.current, this.notifIcon(d.url))
        break
      case 'emoji.updated':
        void emojis.load()
        break
      case 'sound.updated':
        void soundboard.load()
        break
      case 'sound.played':
        void soundboard.onPlayed(d)
        break
      case 'changelog.published':
        void nouveautes.load()
        break
      case 'events.updated':
        evenements.remplacer(d.events)
        break
      case 'limits.updated':
        this.limits = mergeLimits(this.limits, d)
        break
      case 'presence':
        if (d.online) this.online[d.user_id] = true
        else { delete this.online[d.user_id]; delete this.activities[d.user_id] }
        break
      case 'message.created':
        sonde.reception()
        this.onMessageCreated(d as Message)
        if (d.dm_id && d.author?.id !== this.meId) reproposerNotifications()
        if (d.channel_id && d.reply_to) videos.changed(d.channel_id) // le nombre de réponses d'une carte
        break
      case 'message.updated':
        this.onMessageUpdated(d as Message)
        break
      case 'message.deleted':
        this.removeMessage(convKeyOf(d), d.id)
        if (d.channel_id) videos.changed(d.channel_id)
        break
      case 'reaction.updated':
        this.onReaction(d)
        videos.reaction(d.message_id, d.emoji, d.added, d.user_id === this.meId)
        break
      case 'poll.voted':
        this.onVote(d)
        break
      case 'poll.closed': {
        const m = this.findMessage(d.message_id)
        if (m?.poll) m.poll.closes_at = d.closes_at
        break
      }
      case 'mention':
        this.onMention(d as Message)
        break
      case 'channel.created': {
        const det = this.details[d.server_id]
        const c = d.channel as Channel
        if (!det || det.channels.some((x) => x.id === c.id)) break
        const ref = d.after ? det.channels.find((x) => x.id === d.after && x.kind === c.kind) : undefined
        if (ref) c.position = ref.position + 0.5
        det.channels.push(c)
        det.channels.sort((a, b) => (a.kind === b.kind ? a.position - b.position : a.kind < b.kind ? 1 : -1))
        break
      }
      case 'channel.updated': {
        const c = this.details[d.server_id]?.channels.find((c) => c.id === d.id)
        if (c) c.name = d.name
        break
      }
      case 'channel.reordered': {
        const det = this.details[d.server_id]
        if (!det) break
        ;(d.ids as string[]).forEach((id, i) => { const c = det.channels.find((c) => c.id === id); if (c) c.position = i + 1 })
        det.channels.sort((a, b) => (a.kind === b.kind ? a.position - b.position : a.kind < b.kind ? 1 : -1))
        break
      }
      case 'banner.updated':
        if (d.color) this.banners[d.user_id] = d.color
        else delete this.banners[d.user_id]
        for (const det of Object.values(this.details)) { const m = det.members.find((m) => m.id === d.user_id); if (m) m.banner_color = d.color }
        break
      case 'channel.deleted': {
        const det = this.details[d.server_id]
        if (det) det.channels = det.channels.filter((c) => c.id !== d.id)
        this.dropChannel(d.id)
        break
      }
      case 'server.updated': {
        const s = this.servers.find((s) => s.id === d.id)
        if (s) s.name = d.name
        if (this.details[d.id]) this.details[d.id].server.name = d.name
        break
      }
      case 'server_icon.updated': {
        const s = this.servers.find((s) => s.id === d.id)
        if (s) s.icon_version = d.version
        if (this.details[d.id]) this.details[d.id].server.icon_version = d.version
        break
      }
      case 'server.deleted':
        this.dropServer(d.id)
        break
      case 'member.joined': {
        const det = this.details[d.server_id]
        if (d.member.online) this.online[d.member.id] = true
        if (det && !det.members.some((m) => m.id === d.member.id)) {
          det.members.push({ ...d.member, online: !!this.online[d.member.id] })
          this.loadPeople()
          void this.reloadServer(d.server_id)
        }
        else if (!det && d.member.id === this.meId) void this.refreshServers()
        break
      }
      case 'member.left':
        if (d.user_id === this.meId) {
          if (d.kind) notify.fail(`Tu as été ${d.kind === 'ban' ? 'banni' : 'expulsé'} de « ${this.servers.find((s) => s.id === d.server_id)?.name ?? 'ce serveur'} »${d.reason ? ` : ${d.reason}` : ''}`)
          this.dropServer(d.server_id)
        } else if (this.details[d.server_id]) this.details[d.server_id].members = this.details[d.server_id].members.filter((m) => m.id !== d.user_id)
        break
      case 'roles.updated':
        if (this.details[d.server_id]) void this.reloadServer(d.server_id)
        break
      case 'member.timeout': {
        const m = this.details[d.server_id]?.members.find((m) => m.id === d.user_id)
        if (m) m.timeout_until = d.until
        if (d.user_id === this.meId) {
          void this.reloadServer(d.server_id)
          if (d.until) notify.fail(`Tu es exclu temporairement${d.reason ? ` : ${d.reason}` : ''}`)
          else notify.info('Ton exclusion temporaire est levée')
        }
        break
      }
      case 'member.warned':
        notify.fail(`Avertissement de la modération${d.reason ? ` : ${d.reason}` : ''}`)
        break
      case 'member.nickname': {
        const m = this.details[d.server_id]?.members.find((m) => m.id === d.user_id)
        if (m) m.nickname = d.nickname
        break
      }
      case 'messages.deleted':
        for (const id of d.ids) this.removeMessage(channelKey(d.channel_id), id)
        break
      case 'voice.moved':
        if (voice.channelId === d.from || (voice.channelId === null && voice.dropped?.id === d.from && Date.now() - (voice.dropped?.at ?? 0) < 5000)) {
          notify.info(`${d.by} t'a déplacé dans ${d.to_name}`)
          const vue = router.current
          if (vue.name === 'channel' && vue.channelId === d.from) router.go(hrefs.channel(vue.serverId, d.to))
          void voice.move(d.to)
        }
        break
      case 'voice.disconnected':
        notify.info('Tu as été déconnecté du vocal par la modération')
        break
      case 'voice.state': {
        const list = (this.voice[d.channel_id] ?? []).filter((p) => p.user_id !== d.user_id)
        if (d.joined) list.push({ user_id: d.user_id, pseudo: d.pseudo, since: d.at })
        else void this.refreshVoiceStats(d.server_id)
        this.voice[d.channel_id] = list
        break
      }
      case 'watch.state':
        this.setWatch(d.channel_id, d)
        break
      case 'music.state':
        this.setWatch(d.channel_id, d, false, 'music')
        break
      case 'cinema.state':
        this.setWatch(d.channel_id, d, false, 'cinema')
        break
      case 'draw.state':
        draw.setState(d.channel_id, d)
        break
      case 'draw.private':
        draw.setPrivate(d.channel_id, d)
        break
      case 'draw.chat':
        draw.addChat(d.channel_id, d)
        break
      case 'draw.ops':
        draw.applyOps(d.channel_id, d, this.meId)
        break
      case 'videos.changed':
        videos.changed(d.channel_id)
        break
      case 'voice.share': {
        const p = this.voice[d.channel_id]?.find((p) => p.user_id === d.user_id)
        if (p) p[d.source as 'screen' | 'camera'] = d.on
        break
      }
      case 'voice.mod': {
        const p = this.voice[d.channel_id]?.find((p) => p.user_id === d.user_id)
        if (p) Object.assign(p, { mic_off: d.mic_off, sound_off: d.sound_off })
        break
      }
    }
  }

  /** Recharge le détail d'un serveur (rôles, permissions, membres) et programme le rechargement à la fin de ma propre exclusion. */
  async reloadServer(id: string) {
    try {
      const det = await api.server(id)
      if (!this.details[id]) return
      const gardes = new Set(det.channels.map((c) => c.id))
      const connus = new Set(this.details[id].channels.map((c) => c.id))
      for (const c of this.details[id].channels) if (!gardes.has(c.id)) this.dropChannel(c.id)
      this.details[id] = det
      if (det.channels.some((c) => isVoiceKind(c.kind) && !connus.has(c.id))) void this.refreshVoice(id)
      const s = this.servers.find((s) => s.id === id)
      if (s) s.owner_id = det.server.owner_id
      clearTimeout(this.timeoutTimers[id])
      const until = det.members.find((m) => m.id === this.meId)?.timeout_until
      if (until && Date.parse(until) > Date.now()) this.timeoutTimers[id] = setTimeout(() => void this.reloadServer(id), Date.parse(until) - Date.now() + 500)
    } catch { /* rechargé au prochain évènement */ }
  }
  private timeoutTimers: Record<string, ReturnType<typeof setTimeout>> = {}

  private dropChannel(id: string) {
    delete this.convs[channelKey(id)]
    delete this.unread[channelKey(id)]
    delete this.notifs[channelKey(id)]
    delete this.voice[id]
    delete this.watch[id]
    delete this.music[id]
    delete this.cinema[id]
    draw.drop(id)
    videos.drop(id)
  }

  async refreshServers() {
    this.servers = await api.servers()
    const nouveaux = this.servers.filter((s) => !this.details[s.id])
    if (nouveaux.length) this.loadPeople()
    await Promise.all(nouveaux.map((s) => this.loadServer(s.id)))
  }

  dropServer(id: string) {
    this.servers = this.servers.filter((s) => s.id !== id)
    for (const c of this.details[id]?.channels ?? []) {
      delete this.convs[channelKey(c.id)]
      delete this.unread[channelKey(c.id)]
      delete this.notifs[channelKey(c.id)]
      delete this.voice[c.id]
    }
    delete this.details[id]
  }

  // --- messages ---

  conv(key: ConvKey): Conv {
    return this.convs[key] ?? emptyConv()
  }

  private charger(key: ConvKey, travail: () => Promise<void>): Promise<void> {
    const rejeu: (() => void)[] = []
    const fini = travail().finally(() => {
      if (this.chargements.get(key)?.rejeu === rejeu) this.chargements.delete(key)
      if (this.convs[key]?.loaded) for (const f of rejeu) f()
    })
    this.chargements.set(key, { fini, rejeu })
    return fini
  }

  private async fetchFirstPage(key: ConvKey, recue?: MessagePage) {
    const page = recue ?? (key.startsWith('c:') ? await api.channelMessages(key.slice(2), undefined, PAGE) : await api.dmMessages(key.slice(2), undefined, PAGE))
    this.envois.confirmer(page.messages)
    this.convs[key] = { messages: page.messages, hasMore: page.has_more, loading: false, loaded: true }
    void api.reads(key).then((l) => (this.reads[key] = Object.fromEntries(l.map((r) => [r.user_id, r]))), () => {})
  }

  private rafraichir(key: ConvKey, dernier?: string) {
    return this.charger(key, () => this.relire(key, dernier))
  }

  private async relire(key: ConvKey, dernier?: string) {
    const page = key.startsWith('c:') ? await api.channelMessages(key.slice(2), undefined, PAGE) : await api.dmMessages(key.slice(2), undefined, PAGE)
    const c = this.convs[key]
    const premier = page.messages[0]?.id
    if (!c || !premier || !dernier || (page.has_more && idAfter(premier, dernier))) return this.fetchFirstPage(key, page)
    this.envois.confirmer(page.messages)
    const fin = page.messages.at(-1)!.id
    const connus = new Map(c.messages.map((m) => [m.id, m]))
    const memes = (m: Message) => {
      const avant = connus.get(m.id)
      return avant && JSON.stringify(avant) === JSON.stringify(m) ? avant : m
    }
    c.messages = [...(page.has_more ? c.messages.filter((m) => idAfter(premier, m.id)) : []), ...page.messages.map(memes), ...c.messages.filter((m) => idAfter(m.id, fin))]
    void api.reads(key).then((l) => (this.reads[key] = Object.fromEntries(l.map((r) => [r.user_id, r]))), () => {})
  }

  /** Icône (déjà chargée) du serveur visé par l'adresse d'une notification (« /#/s/<serveur>/… »). */
  private notifIcon(url: string): string {
    const s = this.servers.find((s) => url.startsWith(`/#/s/${s.id}`))
    return s ? serverIcons.src(s.id, s.icon_version) : ''
  }

  /** Avatars à afficher sous chaque message : les autres membres, sous le dernier message chargé qu'ils ont vu. */
  readers(key: ConvKey): Record<string, Read[]> {
    const out: Record<string, Read[]> = {}
    const msgs = this.convs[key]?.messages ?? []
    for (const r of Object.values(this.reads[key] ?? {})) {
      if (r.user_id === this.meId) continue
      const m = msgs.filter((x) => !idAfter(x.id, r.last_id)).at(-1)
      if (m) (out[m.id] ??= []).push(r)
    }
    for (const l of Object.values(out)) l.sort((a, b) => a.read_at.localeCompare(b.read_at))
    return out
  }

  /** Affiche une conversation : charge la première page, efface la pastille et les mentions lues. */
  async open(key: ConvKey | null) {
    const avant = this.current
    this.current = key
    if (!key) return
    const n = this.unread[key]
    if (n) this.nouveaux[key] = { apres: this.dernierLu[key] ?? '0', n }
    else if (key !== avant) delete this.nouveaux[key]
    delete this.unread[key]
    this.markMentionsRead(key)
    if (this.convs[key]?.loaded) {
      if (document.hasFocus()) this.markRead(key)
      return
    }
    if (this.convs[key]?.loading || (this.convs[key]?.echec && key === avant)) return
    await this.rouvrir(key)
  }

  async rouvrir(key: ConvKey) {
    if (this.convs[key]?.loaded || this.convs[key]?.loading) return
    this.convs[key] = { ...emptyConv(), loading: true, echec: this.convs[key]?.echec }
    try {
      await this.charger(key, () => this.fetchFirstPage(key))
      if (this.current === key && document.hasFocus()) this.markRead(key)
    } catch (e) {
      this.convs[key] = { ...emptyConv(), echec: refus(e) ? 'refus' : 'panne' }
    }
  }

  async loadOlder(key: ConvKey, avantAjout?: () => void) {
    const c = this.convs[key]
    if (!c || c.loading || !c.hasMore || c.messages.length === 0) return
    c.loading = true
    try {
      const before = c.messages[0].id
      const page = key.startsWith('c:') ? await api.channelMessages(key.slice(2), before, PAGE) : await api.dmMessages(key.slice(2), before, PAGE)
      const known = new Set(c.messages.map((m) => m.id))
      avantAjout?.()
      c.messages = [...page.messages.filter((m) => !known.has(m.id)), ...c.messages]
      c.hasMore = page.has_more
    } finally {
      c.loading = false
    }
  }

  /**
   * Message trop ancien pour la pagination vers le haut : remplace l'historique chargé par les messages depuis `id` jusqu'au présent
   * (pas de trou, les nouveaux messages continuent de s'ajouter). Faux si le message n'existe plus ou si le présent est à plus de MAX_JUMP messages.
   */
  loadFrom(key: ConvKey, id: string): Promise<boolean> {
    return this.loadAfter(key, (BigInt(id) - 1n).toString(), id)
  }

  async loadAfter(key: ConvKey, after: string, first?: string): Promise<boolean> {
    const c = this.convs[key]
    if (!c) return false
    const fetchAfter = (after: string) => key.startsWith('c:') ? api.channelMessages(key.slice(2), undefined, 100, after) : api.dmMessages(key.slice(2), undefined, 100, after)
    const msgs: Message[] = []
    for (let more = true; more; ) {
      const page = await fetchAfter(after)
      if (msgs.length === 0 && (!page.messages.length || (first && page.messages[0].id !== first))) return false
      msgs.push(...page.messages)
      more = page.has_more
      if (more && msgs.length >= MAX_JUMP) return false
      after = page.messages.at(-1)?.id ?? after
    }
    const last = msgs.at(-1)!.id
    c.messages = [...msgs, ...c.messages.filter((m) => idAfter(m.id, last))]
    c.hasMore = true
    return true
  }

  repondre(key: ConvKey, message: Message) {
    this.reply = { key, message }
    flushSync()
  }

  async send(key: ConvKey, content: string, fileIds: string[] = [], replyTo?: string, poll?: NewPoll, envoi?: string) {
    const signature = JSON.stringify([key, content, fileIds, replyTo, poll?.options, poll?.multiple])
    const cle = envoi ?? this.clesEnvoi.get(signature) ?? crypto.randomUUID()
    if (!envoi) this.clesEnvoi.set(signature, cle)
    const m = key.startsWith('c:') ? await api.sendChannelMessage(key.slice(2), content, fileIds, replyTo, poll, cle) : await api.sendDMMessage(key.slice(2), content, fileIds, replyTo, poll, cle)
    this.clesEnvoi.delete(signature)
    this.envois.confirmer([m])
    this.remonter(key)
    this.appendMessage(key, m) // sans attendre l'évènement du WebSocket (dédoublonné ensuite)
    return m
  }

  envoyer(key: ConvKey, content: string, fichiers: DraftFile[] = [], reponse?: Message) {
    return this.envois.ajouter({
      id: crypto.randomUUID(), key, content, fichiers, created_at: new Date().toISOString(),
      ...(reponse ? { reponse: { id: reponse.id, author: reponse.author, content: reponse.content.slice(0, 120) } } : {}),
    })
  }

  private async preparer(e: Envoi) {
    const attendus = e.fichiers.filter((f) => !f.id)
    if (attendus.some((f) => !f.file)) {
      const gardes = await restoreFiles(ENVOI + e.id)
      for (const f of attendus) f.file ??= gardes.find((g) => g.name === f.name && g.size === f.size)
    }
    for (const f of attendus) {
      if (!f.file) throw new ApiError(410, 'fichier_perdu', `« ${f.name} » n’est plus sur cet appareil. Joins-le de nouveau.`)
      try {
        f.id = (await uploadAttachment(f.file)).id
      } catch (err) {
        f.refus = refusFichier(err)
        throw err
      }
    }
  }

  private async poster(e: Envoi) {
    const envoyer = () => this.send(e.key, e.content, e.fichiers.map((f) => f.id!), e.reponse?.id, undefined, e.id)
    try {
      await envoyer()
    } catch (err) {
      if (!(err instanceof ApiError) || err.code !== 'invalid_files' || !e.fichiers.every((f) => f.file)) throw err
      for (const f of e.fichiers) f.id = (await uploadAttachment(f.file!, true)).id
      await envoyer()
    }
  }

  private envoiEchoue(e: Envoi, erreur: unknown) {
    e.reseau = !(erreur instanceof ApiError) || erreur.status === 0
    const refus = e.fichiers.find((f) => f.refus)?.refus
    for (const f of e.fichiers) f.refus = undefined
    e.definitif = refus?.definitif || (erreur instanceof ApiError && erreur.code === 'fichier_perdu')
    if (erreur instanceof ApiError && erreur.code === 'slowmode') e.attendre = Date.now() + Number(erreur.data.retry_after ?? 0) * 1000
    const groupe = erreur instanceof ApiError && erreur.code === 'rate_limited'
    e.erreur = refus?.texte ?? (e.reseau ? 'Connexion au serveur impossible.' : groupe ? erreur.message : messageOf(erreur, 'Le serveur a rencontré une erreur.'))
    if (this.current !== e.key) notify.error(erreur, "Un message n'a pas pu être envoyé")
  }

  private remonter(key: ConvKey) {
    const i = this.dms.findIndex((d) => `d:${d.id}` === key)
    if (i > 0) this.dms = [this.dms[i], ...this.dms.toSpliced(i, 1)]
  }

  private appendMessage(key: ConvKey, m: Message) {
    this.chargements.get(key)?.rejeu.push(() => this.appendMessage(key, m))
    const c = this.convs[key]
    if (!c?.loaded || c.messages.some((x) => x.id === m.id)) return
    const apres = c.messages.findLastIndex((x) => idAfter(m.id, x.id))
    c.messages.splice(apres + 1, 0, m)
  }

  private async relireDms() {
    this.dms = await api.dms()
    for (const d of this.dms) if (d.online) this.online[d.other.id] = true
  }

  private onMessageCreated(m: Message) {
    const key = convKeyOf(m)
    this.envois.confirmer([m])
    const dm = m.dm_id ? this.dms.find((d) => d.id === m.dm_id) : undefined
    if (dm) dm.last_message = { id: m.id, author_id: m.author.id, content: m.content, created_at: m.created_at }
    else if (m.dm_id) void this.relireDms().then(() => this.loadPeople())
    this.remonter(key)
    this.appendMessage(key, m)
    const mine = m.author.id === this.meId
    this.stopTyping(key, m.author.id)
    if (!mine && this.current !== key) {
      if (!this.unread[key]) this.dernierLu[key] = (BigInt(m.id) - 1n).toString()
      this.unread[key] = (this.unread[key] ?? 0) + 1
    }
    else if (!mine && document.hasFocus()) this.markRead(key)
  }

  private onTyping(key: ConvKey, userId: string, pseudo: string) {
    if (userId === this.meId) return
    this.typing[key] = { ...this.typing[key], [userId]: pseudo }
    const id = key + userId
    clearTimeout(this.typingTimers.get(id))
    this.typingTimers.set(id, setTimeout(() => this.stopTyping(key, userId), 5000))
  }

  private stopTyping(key: ConvKey, userId: string) {
    clearTimeout(this.typingTimers.get(key + userId))
    this.typingTimers.delete(key + userId)
    const t = this.typing[key]
    if (t && userId in t) delete t[userId]
  }

  /** Noms des personnes qui écrivent dans la conversation. */
  typingNames(key: ConvKey): string[] {
    const serveur = key.startsWith('c:') ? this.channel(key.slice(2))?.server.id : undefined
    return Object.entries(this.typing[key] ?? {}).map(([id, pseudo]) => this.nomDe(id, pseudo, serveur))
  }

  private onMessageUpdated(m: Message) {
    this.chargements.get(convKeyOf(m))?.rejeu.push(() => this.onMessageUpdated(m))
    const dernier = this.dms.find((d) => d.last_message?.id === m.id)?.last_message
    if (dernier) dernier.content = m.content
    const c = this.convs[convKeyOf(m)]
    const i = c?.messages.findIndex((x) => x.id === m.id) ?? -1
    if (!c || i < 0) return
    // Les réactions de l'évènement sont calculées pour l'auteur de la modification : on garde les nôtres.
    c.messages[i] = { ...m, reactions: c.messages[i].reactions }
    for (const r of c.messages) if (r.reply_to?.id === m.id) r.reply_to.content = [...m.content].slice(0, 120).join('')
  }

  /** Supprime le message côté serveur puis l'ôte de l'affichage sans attendre l'évènement temps réel. */
  async deleteMessage(key: ConvKey, id: string) {
    await api.deleteMessage(id)
    this.removeMessage(key, id)
  }

  private removeMessage(key: ConvKey, id: string) {
    this.chargements.get(key)?.rejeu.push(() => this.removeMessage(key, id))
    const c = this.convs[key]
    if (c) {
      c.messages = c.messages.filter((m) => m.id !== id)
      for (const r of c.messages) if (r.reply_to?.id === id) r.reply_to = null
    }
    if (this.reply?.message.id === id) this.reply = null
    this.mentions = this.mentions.filter((x) => x.message_id !== id)
    if (this.dms.some((d) => d.last_message?.id === id)) void this.relireDms().catch(() => {})
  }

  private onReaction(d: { message_id: string; emoji: string; user_id: string; pseudo?: string; added: boolean }) {
    for (const c of Object.values(this.convs)) {
      const m = c.messages.find((x) => x.id === d.message_id)
      if (!m) continue
      const r = m.reactions.find((x) => x.emoji === d.emoji)
      const mine = d.user_id === this.meId
      if (d.added) {
        if (r && mine && r.me) return // déjà pris en compte localement
        const who = { id: d.user_id, pseudo: d.pseudo ?? '' }
        if (r) { r.count++; if (mine) r.me = true; if (!r.users.some((x) => x.id === who.id)) r.users.push(who) }
        else m.reactions.push({ emoji: d.emoji, count: 1, me: mine, users: [who] })
      } else if (r) {
        if (mine && !r.me) return
        r.count--
        if (mine) r.me = false
        r.users = r.users.filter((x) => x.id !== d.user_id)
        if (r.count <= 0) m.reactions = m.reactions.filter((x) => x.emoji !== d.emoji)
      }
      return
    }
  }

  private findMessage(id: string) {
    for (const c of Object.values(this.convs)) {
      const m = c.messages.find((x) => x.id === id)
      if (m) return m
    }
  }

  private onVote(d: { message_id: string; user_id: string; options: string[]; counts: Record<string, number> }) {
    for (const c of Object.values(this.convs)) {
      const m = c.messages.find((x) => x.id === d.message_id)
      if (!m?.poll) continue
      for (const o of m.poll.options) {
        o.votes = d.counts[o.id] ?? 0
        if (d.user_id === this.meId) o.me = d.options.includes(o.id)
      }
      return
    }
  }

  /** Vote (recliquer sur son choix le retire) ; les totaux viennent de l'évènement. */
  async vote(m: Message, optionId: string) {
    if (m.poll?.options.find((o) => o.id === optionId)?.me) await api.unvote(m.id, optionId)
    else await api.vote(m.id, optionId)
  }

  /** Ajoute ou retire sa réaction (mise à jour immédiate, annulée en cas d'erreur). */
  async toggleReaction(m: Message, emoji: string) {
    const r = m.reactions.find((x) => x.emoji === emoji)
    const had = !!r?.me
    this.onReaction({ message_id: m.id, emoji, user_id: this.meId, pseudo: this.pseudo, added: !had })
    try {
      if (had) await api.unreact(m.id, emoji)
      else await api.react(m.id, emoji)
    } catch (e) {
      this.onReaction({ message_id: m.id, emoji, user_id: this.meId, pseudo: this.pseudo, added: had })
      throw e
    }
  }

  // --- mentions ---

  private onMention(m: Message) {
    if (this.mentions.some((x) => x.message_id === m.id)) return
    const d = m.channel_id ? Object.values(this.details).find((s) => s.channels.some((c) => c.id === m.channel_id)) : undefined
    this.mentions.unshift({
      message_id: m.id, channel_id: m.channel_id, server_id: d?.server.id, dm_id: m.dm_id,
      author: m.author, content: m.content, created_at: m.created_at, group: (m as Message & { group_mention?: boolean }).group_mention,
    })
    if (this.current && convKeyOf(m) === this.current) this.markMentionsRead(this.current)
  }

  private get counted() {
    const ignored = this.notifySettings.ignore_group ?? []
    return this.mentions.filter((m) => !(m.group && m.server_id && ignored.includes(m.server_id)))
  }

  mentionCount(key: ConvKey): number {
    return this.counted.filter((m) => convKeyOf(m) === key).length
  }

  serverMentionCount(serverId: string): number {
    return this.counted.filter((m) => m.server_id === serverId).length
  }

  oublierNouveaux(key: ConvKey) {
    delete this.nouveaux[key]
  }

  /** Marque une conversation lue à la demande de l'utilisateur (action d'une notification). */
  readConv(key: ConvKey) {
    delete this.unread[key]
    this.markMentionsRead(key)
    this.markRead(key, true)
  }

  toutLire(keys: ConvKey[]): { valider: () => void; annuler: () => void } {
    const comptes = keys.map((k) => [k, this.unread[k] ?? 0] as const)
    const mentions = this.mentions.filter((m) => keys.includes(convKeyOf(m)))
    for (const k of keys) this.clearLocalUnread(k)
    return {
      valider: () => {
        for (const k of keys) if (!this.unread[k]) api.markRead(k).catch(() => {})
        if (mentions.length) api.readNotifications(mentions.map((m) => m.message_id)).catch(() => {})
      },
      annuler: () => {
        for (const [k, n] of comptes) if (n) this.unread[k] = n + (this.unread[k] ?? 0)
        this.mentions = [...this.mentions, ...mentions]
      },
    }
  }

  /** Mémorise côté serveur que la conversation est lue (échec ignoré : la pastille reviendra au prochain chargement). */
  private markRead(key: ConvKey, tout = false) {
    delete this.notifs[key]
    platform.cancelNotification(key)
    clearTimeout(this.readTimers.get(key))
    this.readTimers.set(key, setTimeout(() => {
      const c = this.convs[key]
      const dernier = c?.loaded ? c.messages.at(-1)?.id : undefined
      if (tout || dernier) api.markRead(key, tout ? undefined : dernier).catch(() => {})
    }, 300)) // regroupe les rafales de messages
  }

  /** Lecture faite depuis un autre appareil : efface pastille et mentions sans rappeler le serveur. */
  private clearLocalUnread(key: ConvKey) {
    delete this.unread[key]
    delete this.notifs[key]
    this.mentions = this.mentions.filter((m) => convKeyOf(m) !== key)
  }

  private markMentionsRead(key: ConvKey) {
    const ids = this.mentions.filter((m) => convKeyOf(m) === key).map((m) => m.message_id)
    if (!ids.length) return
    this.mentions = this.mentions.filter((m) => !ids.includes(m.message_id))
    api.readNotifications(ids).catch(() => {})
  }

  // --- aides ---

  channel(channelId: string): { server: Server; channel: Channel } | null {
    for (const d of Object.values(this.details)) {
      const channel = d.channels.find((c) => c.id === channelId)
      if (channel) return { server: d.server, channel }
    }
    return null
  }

  /** Pseudos connus d'une conversation, pour les mentions. */
  /** Heure d'arrivée (ms) de l'utilisateur dans un salon vocal du serveur, null s'il n'y est pas (ou heure inconnue). */
  voiceSinceOf(serverId: string, userId: string): number | null {
    for (const c of this.details[serverId]?.channels ?? []) {
      const t = Date.parse(this.voice[c.id]?.find((p) => p.user_id === userId)?.since ?? '')
      if (!Number.isNaN(t)) return t
    }
    return null
  }

  /** Présence à afficher : hors ligne, en ligne, absent ou ne pas déranger. */
  presenceOf(id: string): 'off' | Status {
    // on est forcément connecté soi-même, même si le serveur ne nous a pas (encore) listé en ligne
    return id === this.meId || this.online[id] ? (this.statuses[id] ?? 'online') : 'off'
  }

  /** Jeu en cours à afficher pour un utilisateur ('' si aucun ou hors ligne). */
  /** Morceau écouté par une personne présente dans un salon vocal où une session Music2gether est en cours (« 🎵 Écoute … »). */
  listeningOf(id: string): string {
    for (const [cid, ps] of Object.entries(this.voice)) {
      const m = this.music[cid]?.state.meta
      if (m && ps.some((p) => p.user_id === id)) return [m.title, m.artist].filter(Boolean).join(' – ')
    }
    return ''
  }
  activityOf(id: string): string {
    return id === this.meId ? this.localActivity : this.online[id] ? (this.activities[id] ?? '') : ''
  }

  async setStatus(s: Status) {
    const before = this.statuses[this.meId]
    if (s === 'online') delete this.statuses[this.meId]
    else this.statuses[this.meId] = s
    try {
      await api.setStatus(s)
    } catch (e) {
      if (before) this.statuses[this.meId] = before
      else delete this.statuses[this.meId]
      throw e
    }
  }

  async loadNotifySettings() {
    try {
      this.notifySettings = await api.notifySettings()
      this.notifyLus = true
    } catch {
      this.notifyLus = false
    }
  }

  async saveNotifySettings(patch: Partial<NotifySettings>) {
    if (!this.notifyLus) throw new Error('réglages non lus')
    const before = this.notifySettings
    this.notifySettings = { ...before, ...patch }
    try {
      await api.setNotifySettings($state.snapshot(this.notifySettings))
    } catch (e) {
      this.notifySettings = before
      throw e
    }
  }

  /** Permission de l'utilisateur dans un salon (ou au niveau du serveur sans salon). Vraie en message privé. */
  can(serverId: string | undefined, perm: PermKey, channelId?: string): boolean {
    const d = serverId ? this.details[serverId] : undefined
    if (!d) return true // message privé, ou serveur pas encore chargé : le serveur revérifie de toute façon
    const channel = channelId ? d.channels.find((c) => c.id === channelId) : undefined
    return (channel?.permissions ?? d.permissions)?.includes(perm) ?? true
  }

  /** Permission dans la conversation affichée (toujours vraie en message privé). */
  canConv(key: ConvKey | null, perm: PermKey): boolean {
    if (!key?.startsWith('c:')) return true
    const info = this.channel(key.slice(2))
    return info ? this.can(info.server.id, perm, info.channel.id) : true
  }

  /** Noms de rôle, @tous et @présents, pour mettre en évidence leurs mentions dans un message. */
  groupMentionsOf(key: ConvKey | null): string[] {
    const info = key?.startsWith('c:') ? this.channel(key.slice(2)) : null
    return info ? [...MOTS_DE_GROUPE, ...this.rolesDe(info.server.id)] : []
  }

  private rolesDe(serveur: string): string[] {
    return (this.details[serveur].roles ?? []).filter((r) => !r.is_default).map((r) => r.name)
  }

  /** Mentions de groupe proposables à la saisie : seulement si « Prévenir tout le monde ou un rôle » est permis. */
  groupSuggestionsOf(key: ConvKey | null): string[] {
    const info = key?.startsWith('c:') ? this.channel(key.slice(2)) : null
    return info && this.canConv(key, 'mention_everyone') ? [...Object.keys(GROUPES), ...this.rolesDe(info.server.id)] : []
  }

  /** Personnes touchées par @tous ou @présents (membres du serveur, ou membres en ligne), auteur exclu. */
  groupCountOf(key: ConvKey | null, name: string): number | null {
    const info = key?.startsWith('c:') ? this.channel(key.slice(2)) : null
    if (!info || !(name in GROUPES)) return null
    const members = this.details[info.server.id].members.filter((m) => m.id !== this.meId)
    return name === 'tous' ? members.length : members.filter((m) => m.online).length
  }

  pseudosOf(key: ConvKey | null): string[] {
    if (!key) return []
    if (key.startsWith('d:')) {
      const dm = this.dms.find((d) => d.id === key.slice(2))
      return dm ? [this.pseudo, dm.other.pseudo] : [this.pseudo]
    }
    const info = this.channel(key.slice(2))
    return info ? this.details[info.server.id].members.map((m) => m.pseudo) : []
  }

  /** Messages notifiés et mentions non lus, pour l'indicateur de l'onglet / de l'icône. */
  get totalNotifs() {
    const { levels, types } = this.notifySettings
    const total: Record<ConvKey, number> = {}
    for (const m of this.counted) total[convKeyOf(m)] = (total[convKeyOf(m)] ?? 0) + 1
    for (const [k, n] of Object.entries(this.notifs) as [ConvKey, number][]) {
      if (k.startsWith('d:') && (!types.dm || (levels[k.slice(2)] ?? 'all') !== 'all')) continue
      total[k] = Math.max(total[k] ?? 0, n)
    }
    return Object.values(total).reduce((a, n) => a + n, 0)
  }

  prefsChanged() {
    prefs.save()
  }
}

export const app = new AppStore()
suivreNePasDeranger(() => app.statuses[app.meId] === 'dnd')
