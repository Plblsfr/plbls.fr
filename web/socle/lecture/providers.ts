import { ApiError } from '../http'
import { lectureApi } from './api'
import { platform } from '../lib/platform'
import { debug } from '../lib/debuglog.svelte'
import { absolute, castRefusal, castType, lisibleParTele, SUPPORT_TELE, mergeRanges, shiftCues, needsReopen, pickAudio, pickSubtitle, playError, playPrefs, RETRY_DELAYS, retryMessage, saveDue, transientFailure, bufferedAhead, savedQuality, savePlayPrefs, saveQuality, support, effectiveBuffer, refuseCodec, refusedCodecs, type BufferPref, type CastState, type CastTele, type FilmPlayback, type FilmTracks, type Quality, type Range } from './films'

import type Hls from 'hls.js'
import type { FragmentLoaderContext, HlsConfig, Loader } from 'hls.js'
import { Avance, BUDGETS, cachedLoader, type Budget } from './avance'
import { ouvrirDepot, purgerRestes, racineDuNavigateur, type Depot } from './depot'

/** Message affiché pour un code d'erreur du lecteur YouTube (IFrame API). */
export function playerError(code: number): string {
  switch (code) {
    case 2: return 'Lien de vidéo invalide.'
    case 5: return 'Cette vidéo ne peut pas être lue ici.'
    case 100: return 'Vidéo introuvable : supprimée ou privée.'
    case 101:
    case 150: return "Le propriétaire de la vidéo n'autorise pas sa lecture dans une autre application."
    case 153: return 'YouTube refuse de lire cette vidéo ici.'
    default: return 'Lecture impossible.'
  }
}

/** État d'un lecteur, commun à toutes les sources. */
export type PState = 'unstarted' | 'playing' | 'paused' | 'buffering' | 'ended' | 'cued'

export interface Handlers {
  onState(s: PState): void
  /** `media` : l'appareil n'a pas su décoder le flux (et non une erreur de réseau ou d'accès). */
  onError(msg: string, media?: boolean, coupure?: ApiError): void
  onRetry?(msg: string): void
  /** Le navigateur ou la webview a refusé la lecture automatique. */
  onBlocked?(): void
  onTracks?(t: FilmTracks): void
  /** Diffusion sur un autre appareil (télé) : absente tant que le lecteur ne l'annonce pas. */
  onCast?(s: CastState): void
  onTeles?(t: CastTele[] | null): void
}

/**
 * Interface commune des sources de vidéo : « Regarder ensemble » n'en connaît que ces méthodes. Ajouter une source =
 * écrire une fabrique ici et reconnaître ses liens côté serveur (`api/videos.go`).
 */
export interface Adapter {
  /** `full` : lecture, pause, position et vitesse sont synchronisées ; `start` : seul le lancement de la vidéo l'est (direct, clip). */
  readonly sync: 'full' | 'start'
  /** La vitesse de lecture peut être changée (sinon un petit écart n'est pas rattrapé). */
  readonly canRate: boolean
  readonly rateStep?: number
  /** Volume propre à la personne, de 0 à 100 (absent : le lecteur n'en a pas). */
  setVolume?(v: number): void
  setAudio?(n: number): void
  setSubtitle?(n: number | null): void
  /** Sous-titres du lecteur intégré, affichés ou non (absent : la source n'en propose pas). */
  setCaptions?(on: boolean): void
  /** Palier de qualité (Entracte) : rouvre le flux à la même position. */
  setQuality?(q: Quality): void
  setBuffer?(b: BufferPref): void
  /** Préchargement long réservé au Wi-Fi (absent : le lecteur ne précharge pas lui-même). */
  setWifiOnly?(on: boolean): void
  /** Ouvre le choix de l'appareil du navigateur ; renvoie le message à afficher si la diffusion n'a pas pu être proposée. */
  cast?(): Promise<string | null>
  choisirTele?(id: string): void
  fermerTeles?(): void
  load(ref: string, start: number, play: boolean): void
  retry?(): void
  play(): void
  pause(): void
  seek(s: number): void
  time(): number
  /** Durée de la vidéo (s), 0 si inconnue (direct). */
  duration?(): number
  buffered?(): Range[]
  ready?(): boolean
  rate(): number
  setRate(r: number): void
  state(): PState
  destroy(): void
}
export type Factory = (el: HTMLElement, h: Handlers) => Promise<Adapter>

export const PROVIDER_LABEL: Record<string, string> = {
  youtube: 'YouTube', ytmusic: 'YouTube Music', twitch_vod: 'Twitch', twitch_clip: 'Twitch (clip)', twitch_live: 'Twitch (direct)', vimeo: 'Vimeo', dailymotion: 'Dailymotion', file: 'Fichier', page: 'Fichier', simple: 'Lien', film: 'Films et séries',
}

/** Message reçu d'un lecteur intégré : objet, ou JSON en texte ; autre chose : null. */
function parseMessage(data: unknown): Record<string, unknown> | null {
  let d = data
  if (typeof d === 'string') { try { d = JSON.parse(d) } catch { return null } }
  return objet(d)
}
const objet = (x: unknown): Record<string, unknown> | null => x && typeof x === 'object' && !Array.isArray(x) ? (x as Record<string, unknown>) : null
const num = (x: unknown): x is number => typeof x === 'number' && Number.isFinite(x)

/** iframe d'un lecteur : ses messages ne sont acceptés que de son origine et de sa fenêtre. */
function playerFrame(el: HTMLElement, origin: string, onMessage: (data: unknown) => void) {
  const f = document.createElement('iframe')
  f.allowFullscreen = true
  f.allow = 'autoplay; encrypted-media; picture-in-picture; fullscreen'
  f.referrerPolicy = 'strict-origin-when-cross-origin'
  f.style.cssText = 'width:100%;height:100%;border:0'
  el.appendChild(f)
  const listener = (e: MessageEvent) => { if (e.origin === origin && e.source === f.contentWindow) onMessage(e.data) }
  addEventListener('message', listener)
  return { f, post: (m: unknown) => f.contentWindow?.postMessage(JSON.stringify(m), origin), remove: () => { removeEventListener('message', listener); f.remove() } }
}

// --- YouTube : lecteur intégré piloté par postMessage (protocole de l'IFrame API, sans son script) ---

const YT_ORIGIN = 'https://www.youtube-nocookie.com'
const YT_STATE: Record<number, PState> = { [-1]: 'unstarted', 0: 'ended', 1: 'playing', 2: 'paused', 3: 'buffering', 5: 'cued' }

export interface YouTubeInfo { ready?: true; state?: PState; time?: number; duration?: number; rate?: number; error?: number; blocked?: true }

/** Évènement du lecteur YouTube (`onReady`, `onStateChange`, `infoDelivery`…) ramené à ce qu'Estompe en lit. */
export function readYouTube(data: unknown): YouTubeInfo | null {
  const m = parseMessage(data)
  if (!m) return null
  switch (m.event) {
    case 'onReady': return { ready: true }
    case 'onStateChange': return num(m.info) ? { state: YT_STATE[m.info] ?? 'unstarted' } : null
    case 'onError': return { error: num(m.info) ? m.info : 0 }
    case 'onAutoplayBlocked': return { blocked: true }
    case 'onPlaybackRateChange': return num(m.info) ? { rate: m.info } : null
    case 'initialDelivery': case 'infoDelivery': {
      const i = objet(m.info)
      if (!i) return null
      const r: YouTubeInfo = {}
      if (num(i.currentTime)) r.time = i.currentTime
      if (num(i.duration)) r.duration = i.duration
      if (num(i.playbackRate)) r.rate = i.playbackRate
      if (num(i.playerState)) r.state = YT_STATE[i.playerState] ?? 'unstarted'
      return r
    }
  }
  return null
}

const youtube: Factory = async (el, h) => {
  const widget = Math.floor(Math.random() * 1e9)
  let st: PState = 'unstarted'
  let t = 0
  let tAt = performance.now()
  let d = 0
  let r = 1
  let ready = false
  let waiting: { func: string; args: unknown[] }[] = []
  let cc: boolean | null = null
  let relancer = false
  const cache = () => !!platform.pauseLecteurCache && document.hidden
  const suivreVisibilite = () => {
    if (cache()) { if (st === 'playing' || st === 'buffering') { relancer = true; call('pauseVideo') } }
    else if (relancer) { relancer = false; call('playVideo') }
  }
  document.addEventListener('visibilitychange', suivreVisibilite)
  const captions = () => { if (cc !== null) call(cc ? 'loadModule' : 'unloadModule', ['captions']) }
  const set = (s: PState) => { if (s !== st) { st = s; if (s === 'playing') captions(); h.onState(s) } }
  const frame = playerFrame(el, YT_ORIGIN, (data) => {
    const i = readYouTube(data)
    if (!i) return
    if (i.ready && !ready) { ready = true; clearInterval(hello); for (const c of waiting) send(c.func, c.args); waiting = [] }
    if (i.time !== undefined) { t = i.time; tAt = performance.now() }
    if (i.duration !== undefined) d = i.duration
    if (i.rate !== undefined) r = i.rate
    if (i.state) set(i.state)
    if (i.error !== undefined) h.onError(playerError(i.error))
    if (i.blocked) h.onBlocked?.()
  })
  const post = (m: Record<string, unknown>) => frame.post({ ...m, id: widget, channel: 'widget' })
  const listen = () => post({ event: 'listening' })
  let hello: ReturnType<typeof setInterval> | undefined
  frame.f.addEventListener('load', () => { if (!ready) { listen(); clearInterval(hello); hello = setInterval(listen, 250) } })
  const send = (func: string, args: unknown[] = []) => post({ event: 'command', func, args })
  const call = (func: string, args: unknown[] = []) => (ready ? send(func, args) : waiting.push({ func, args }))
  return {
    sync: 'full', canRate: true,
    load: (ref, start, play) => {
      t = start
      tAt = performance.now()
      relancer = play && cache()
      const lancer = play && !relancer
      if (!frame.f.src) {
        const q = new URLSearchParams({ enablejsapi: '1', origin: location.origin, widgetid: String(widget), playsinline: '1', rel: '0', controls: '0', disablekb: '1', fs: '0', start: String(Math.floor(start)), autoplay: lancer ? '1' : '0' })
        if (cc) q.set('cc_load_policy', '1')
        frame.f.src = `${YT_ORIGIN}/embed/${encodeURIComponent(ref)}?${q}`
        return
      }
      call(lancer ? 'loadVideoById' : 'cueVideoById', [{ videoId: ref, startSeconds: start }])
    },
    play: () => { if (cache()) relancer = true; else call('playVideo') }, pause: () => { relancer = false; call('pauseVideo') }, seek: (s) => { t = s; tAt = performance.now(); call('seekTo', [s, true]) },
    time: () => (st === 'playing' ? t + ((performance.now() - tAt) / 1000) * r : t), duration: () => d, rate: () => r, setRate: (x) => call('setPlaybackRate', [x]), setVolume: (v) => call('setVolume', [v]),
    setCaptions: (on) => { cc = on; captions() },
    state: () => st,
    destroy: () => { document.removeEventListener('visibilitychange', suivreVisibilite); clearInterval(hello); frame.remove() },
  }
}

// --- Fichiers directs (MP4, WebM, flux HLS) : lecteur HTML5 d'Estompe ---

const isHls = (u: string) => /\.m3u8(\?|#|$)/i.test(u)

const HLS_MIME = 'application/vnd.apple.mpegurl'
const AVANCE_PRETE = 5

function coupureReseau(statut = 0, requete?: unknown): ApiError {
  let code = statut >= 400 && statut < 500 ? 'stream_expired' : `http_${statut}`
  try {
    const corps = (requete as { response: string | ArrayBuffer }).response
    const lu: unknown = JSON.parse(typeof corps === 'string' ? corps : new TextDecoder().decode(corps)).error
    if (typeof lu === 'string') code = lu
  } catch { return new ApiError(statut, code, '') }
  return new ApiError(statut, code, '')
}

interface Prechargement { budget: () => Budget | null; depot: () => Depot | undefined }

function htmlVideo(el: HTMLElement, h: Handlers, crossOrigin = false, nativeHls: () => boolean = () => false, hlsConfig: Partial<HlsConfig> = {}, prechargement?: Prechargement): { adapter: Adapter; video: HTMLVideoElement; wake: () => void } {
  const v = document.createElement('video')
  v.playsInline = true
  v.preload = 'auto'
  if (crossOrigin) v.crossOrigin = 'anonymous'
  v.style.cssText = 'width:100%;height:100%;background:#000'
  el.appendChild(v)
  let hls: Hls | null = null
  let avance: Avance | null = null
  let buffering = false
  const state = (): PState => {
    if (v.ended) return 'ended'
    if (!v.paused) return buffering || v.readyState < 3 ? 'buffering' : 'playing'
    return v.readyState >= 1 ? 'paused' : 'unstarted'
  }
  const emit = () => h.onState(state())
  v.addEventListener('waiting', () => { buffering = true; emit() })
  for (const ev of ['playing', 'canplay', 'pause', 'ended', 'seeked']) v.addEventListener(ev, () => { if (ev !== 'pause' || !v.seeking) { buffering = false; emit() } })
  v.addEventListener('error', () => {
    debug.log('warn', 'lecteur', `erreur vidéo ${v.error?.code ?? '?'} : ${v.error?.message || 'sans détail'}`)
    h.onError('Cette vidéo ne peut pas être lue (format ou accès refusé par le site qui l\'héberge).', v.error?.code === 3 || v.error?.code === 4, v.error?.code === 2 ? coupureReseau() : undefined)
  })
  const detach = () => { hls?.destroy(); hls = null; avance?.destroy(); avance = null }
  const ranges = () => { const r: Range[] = []; for (let i = 0; i < v.buffered.length; i++) r.push([v.buffered.start(i), v.buffered.end(i)]); return r }
  for (const ev of ['timeupdate', 'seeking']) v.addEventListener(ev, () => avance?.wake())
  const adapter: Adapter = {
    sync: 'full', canRate: true, rateStep: 0.05, setVolume: (x) => { v.volume = x / 100; v.muted = x === 0 },
    load: (ref, start, play) => {
      detach()
      buffering = false
      const go = () => { if (start > 0) v.currentTime = start; if (play) void v.play().catch((e: unknown) => {
        if (e instanceof DOMException && (e.name === 'AbortError' || e.name === 'NotSupportedError')) return
        debug.log('warn', 'lecteur', `lecture refusée : ${e instanceof DOMException ? e.name : String(e)}`)
        h.onState('paused')
      }) }
      const native = () => {
        v.src = ref
        v.addEventListener('loadedmetadata', go, { once: true })
        v.load()
      }
      if (isHls(ref) && !(nativeHls() && v.canPlayType(HLS_MIME))) {
        void Promise.all([import('hls.js'), import('hls.js/dist/hls.worker.js?url')]).then(([{ default: Hls }, { default: workerPath }]) => {
          if (!Hls.isSupported()) {
            if (v.canPlayType(HLS_MIME)) return native()
            return h.onError("Ce flux HLS n'est pas pris en charge par cet appareil.")
          }
          const av = prechargement ? new Avance(prechargement.budget, () => v.currentTime, undefined, { depot: prechargement.depot() }) : null
          const l = new Hls({ workerPath, ...hlsConfig, ...(av ? { fLoader: cachedLoader(Hls.DefaultConfig.loader as new (c: HlsConfig) => Loader<FragmentLoaderContext>, av) } : {}) })
          hls = l
          avance = av
          if (av) l.on(Hls.Events.LEVEL_UPDATED, (_, d) => av.setFragments(d.details.fragments.map((x) => ({ url: x.url, start: x.start, duration: x.duration }))))
          l.on(Hls.Events.ERROR, (_, d) => {
            if (d.details === 'bufferStalledError') debug.log('warn', 'lecteur', `lecture bloquée à ${v.currentTime.toFixed(1)} s, tampon ${bufferedAhead(v.currentTime, ranges()).toFixed(1)} s`)
            if (!d.fatal) return
            debug.log('warn', 'lecteur', `HLS ${d.type} : ${d.details}${d.response ? ` (HTTP ${d.response.code})` : ''}`)
            h.onError('Le flux vidéo ne peut pas être lu (réseau ou accès refusé).', d.type === 'mediaError', d.type === 'networkError' ? coupureReseau(d.response?.code, d.networkDetails) : undefined)
          })
          l.on(Hls.Events.MANIFEST_PARSED, go)
          l.loadSource(ref)
          l.attachMedia(v)
        }).catch(() => v.canPlayType(HLS_MIME) ? native() : h.onError("Le lecteur HLS n'a pas pu être chargé.", false, coupureReseau()))
        return
      }
      native()
    },
    play: () => void v.play().catch(() => {}), pause: () => v.pause(), seek: (s) => { v.currentTime = s },
    time: () => v.currentTime, duration: () => (Number.isFinite(v.duration) ? v.duration : 0), rate: () => v.playbackRate, setRate: (r) => { v.playbackRate = r },
    buffered: () => (avance ? mergeRanges([...ranges(), ...avance.ranges()]) : ranges()),
    ready: () => v.readyState >= 4 || (v.readyState >= 3 && bufferedAhead(v.currentTime, ranges()) >= AVANCE_PRETE),
    state,
    destroy: () => { detach(); v.pause(); v.removeAttribute('src'); v.load(); v.remove() },
  }
  return { adapter, video: v, wake: () => avance?.wake() }
}

const file: Factory = async (el, h) => htmlVideo(el, h).adapter


const ATTENTE_DIRECT_MS = 10_000
export const TAMPON_FILM: Partial<HlsConfig> = { maxBufferLength: 60, maxBufferSize: 100 * 1024 * 1024, backBufferLength: 20 }

const film: Factory = async (el, h) => {
  let ref = ''
  let audio = 0
  let sub: number | null = null
  let pistesActivables = false
  let quality: Quality = 'original'
  let stream: FilmPlayback | null = null
  let offset = 0
  let forceHls = false
  let retried = false
  let gone = false
  let opening = 0
  let savedAt = 0
  let position = 0
  let guet: ReturnType<typeof setTimeout> | undefined
  let relance: ReturnType<typeof setTimeout> | undefined
  let essais = 0
  let panne = false
  let lance = false
  let charge = false
  let duree = 0
  let tele = false
  let audioPending = false
  let subPending = false
  let depot: Depot | undefined
  let depotKey: string | null = null
  const natif = platform.cast?.disponible() ? platform.cast : undefined
  let distant = false
  let distantLecture = false
  let distantFini = false
  let distantVu = false
  let distantErreur = false
  let pourTele = false
  const store = () => { try { return localStorage } catch { return null } }
  const racine = racineDuNavigateur()
  void racine.then((r) => purgerRestes(r))

  const close = () => { if (stream) void lectureApi.close(stream.stream_id).catch(() => {}); stream = null }
  const total = () => stream?.duration || duree || (charge && Number.isFinite(video.duration) ? video.duration + offset : 0)
  const save = () => {
    const duration = total()
    if (!ref || position <= 0 || !Number.isFinite(duration) || duration <= 0) return
    savedAt = Date.now()
    void lectureApi.progress(ref, position, duration).catch(() => {})
  }
  const showSubtitle = () => {
    for (let i = 0; i < video.textTracks.length; i++) {
      const mode = pistesActivables && i === sub ? 'showing' : 'disabled'
      if (video.textTracks[i].mode !== mode) video.textTracks[i].mode = mode
    }
  }
  const open = async (start: number, play: boolean) => {
    const turn = ++opening
    clearTimeout(guet)
    clearTimeout(relance)
    relance = undefined
    lance = play
    close()
    if (audioPending) {
      const pref = playPrefs(store()).audio
      const tracks = pref === 'auto' ? [] : await lectureApi.item(ref).then((i) => i.audio ?? [], () => null)
      if (gone || turn !== opening) return
      if (audioPending) audio = pickAudio(tracks ?? [], pref)
      audioPending &&= tracks === null
    }
    const ask = (q: Quality) => lectureApi.playback(ref, {
      direct: !forceHls,
      audio, quality: q, start, support: distant || pourTele ? SUPPORT_TELE : support((t) => video.canPlayType(t), refusedCodecs(store())),
    })
    try {
      let p: FilmPlayback
      try { p = await ask(quality) } catch (e) {
        if (!(e instanceof ApiError && e.status === 400 && quality !== 'original')) throw e
        quality = 'original'
        p = await ask(quality)
      }
      if (gone || turn !== opening) { void lectureApi.close(p.stream_id).catch(() => {}); return }
      if (p.mode === 'hls' && !tele) {
        const key = p.cache ?? null
        if (!depot || key === null || key !== depotKey) {
          const old = depot
          depot = undefined
          void old?.close(true)
          const opened = await ouvrirDepot(key, await racine)
          if (gone || turn !== opening) { void opened.close(false); void lectureApi.close(p.stream_id).catch(() => {}); return }
          depot = opened
          depotKey = key
        }
      }
      stream = p
      panne = false
      duree = p.duration
      debug.log('info', 'lecteur', `flux ${p.mode}, qualité ${p.quality ?? quality}`)
      if (p.mode === 'direct' && play) guet = setTimeout(() => { if (stream === p && video.readyState < 2) repli(`aucune image après ${ATTENTE_DIRECT_MS / 1000} s en lecture directe`) }, ATTENTE_DIRECT_MS)
      offset = p.offset ?? 0
      position = start
      if (subPending) sub = pickSubtitle(p.subtitles, playPrefs(store()).subtitles, p.audio[audio])
      subPending = false
      pistesActivables = false
      video.querySelectorAll('track').forEach((t) => t.remove())
      for (const s of p.subtitles) {
        const t = video.appendChild(document.createElement('track'))
        t.kind = 'subtitles'
        t.label = s.label ?? s.language ?? `Piste ${s.n + 1}`
        if (s.language) t.srclang = s.language
        t.addEventListener('load', () => shiftCues(t.track.cues, p.offset ?? 0), { once: true })
        t.src = lectureApi.base + s.url
      }
      showSubtitle()
      h.onTracks?.({ audio: p.audio, subtitles: p.subtitles, audioN: audio, subN: sub, qualities: p.qualities, quality: p.quality ?? quality, intro: p.intro ?? null, outro: p.outro ?? null })
      charge = true
      adapter.load(lectureApi.base + p.url, Math.max(0, start - offset), play && !distant)
      if (distant) void envoyer(p, start, play)
    } catch (e) {
      if (!gone && turn === opening) echouer(e)
    }
  }
  const reprendre = (e: unknown): boolean => {
    const delai = RETRY_DELAYS[essais]
    if (!h.onRetry || delai === undefined || !transientFailure(e)) return false
    essais++
    panne = true
    close()
    debug.log('info', 'lecteur', `nouvelle tentative ${essais} dans ${delai / 1000} s`)
    h.onRetry(retryMessage(e))
    h.onState(lance ? 'buffering' : 'paused')
    relance = setTimeout(() => void open(position, lance), delai)
    return true
  }
  const abandonner = (m: string) => { panne = true; close(); h.onError(m) }
  const echouer = (e: unknown) => { if (!reprendre(e)) abandonner(playError(e)) }
  const repli = (m: string, media = false, coupure?: ApiError) => {
    clearTimeout(guet)
    if (gone || panne) return
    if (charge && !distant && video.seeking) position = now()
    if (ref && coupure && reprendre(coupure)) return
    const copied = stream?.mode === 'hls' && stream.video?.copy ? stream.video.codec : null
    if (ref && media && copied && copied !== 'h264' && !refusedCodecs(store()).includes(copied)) {
      refuseCodec(store(), copied)
      debug.log('info', 'lecteur', `vidéo ${copied} recopiée illisible sur cet appareil : repli sur le flux réencodé`)
      void open(position, true)
      return
    }
    if (!ref || retried) { abandonner(coupure ? playError(coupure) : m); return }
    retried = true
    forceHls = true
    debug.log('info', 'lecteur', 'repli sur le flux transcodé (HLS)')
    void open(position, coupure ? lance : true)
  }
  const { adapter, video, wake } = htmlVideo(el, {
    ...h,
    onState: (s) => { if (s === 'playing' && !panne) { retried = false; essais = 0; clearTimeout(guet) } if (!distant && !relance) h.onState(s) },
    onError: repli,
  }, true, () => tele, TAMPON_FILM, {
    budget: () => BUDGETS[effectiveBuffer(playPrefs(store()), platform.network?.kind() ?? 'unknown')],
    depot: () => depot,
  })
  const unwatch = platform.network?.watch(wake)
  const remote = video.remote as RemotePlayback | undefined
  const ask = async (): Promise<string | null> => {
    try { await remote!.prompt(); return null } catch (e) {
      const name = e instanceof DOMException ? e.name : ''
      debug.log('info', 'lecteur', `diffusion non proposée : ${name || String(e)}`)
      return castRefusal(name)
    }
  }
  const now = () => (distant || panne ? position : absolute(video.currentTime, offset))
  const envoyer = async (p: FilmPlayback, start: number, play: boolean) => {
    const titre = await lectureApi.item(ref).then((i) => i.title, () => '')
    if (gone || stream !== p || !natif) return
    const decale = (p.offset ?? 0) > 0
    natif.diffuser({
      url: lectureApi.base + p.url, type: castType(p.mode), titre, position: Math.max(0, start - (p.offset ?? 0)), lecture: play,
      sousTitres: decale ? [] : p.subtitles.map((t) => ({ url: lectureApi.base + t.url, langue: t.language ?? '', label: t.label ?? t.language ?? `Piste ${t.n + 1}` })),
      sousTitre: decale ? null : sub,
    })
  }
  const versTele = async (): Promise<string | null> => {
    if (!natif || !stream) return null
    if (distant) { natif.appareil(); return null }
    if (!lisibleParTele(stream)) {
      pourTele = true
      await open(now(), !video.paused)
      pourTele = false
      if (gone || !stream) return null
    }
    await envoyer(stream, now(), true)
    return null
  }
  const suivre = natif?.ecouter((e) => {
    if (gone) return
    h.onCast?.(e.etat)
    h.onTeles?.(e.teles ?? null)
    if (e.etat === 'connected') {
      if (!distant) { distant = true; video.pause() }
      if (e.position > 0) position = absolute(e.position, offset)
      const avant = distantFini ? 'ended' : distantLecture ? 'playing' : 'paused'
      const nouveau = e.fini ? 'ended' : e.lecture ? 'playing' : 'paused'
      const premier = !distantVu
      distantVu = true
      distantLecture = e.lecture
      distantFini = e.fini
      if (premier || nouveau !== avant) h.onState(nouveau)
      const refus = !!e.erreur && !distantErreur
      distantErreur = !!e.erreur
      if (refus) h.onError('La télé n’a pas réussi à lire cette vidéo. Réessaie, ou choisis une qualité plus basse.')
      if (stream && saveDue(savedAt, Date.now())) save()
    } else if (distant && e.etat === 'disconnected') {
      distant = false
      distantVu = false
      distantErreur = false
      save()
      if (stream) void open(position, false)
      h.onState('paused')
    }
  })
  if (natif) h.onCast?.(natif.etat())
  const reachable = (url: string) => new Promise<boolean>((ok) => {
    const probe = document.createElement('video')
    probe.preload = 'none'
    probe.src = url
    const r = probe.remote as RemotePlayback | undefined
    if (!r) { ok(true); return }
    let watch: number | undefined
    let answered = false
    const release = () => { if (watch !== undefined) void r.cancelWatchAvailability(watch).catch(() => {}); probe.removeAttribute('src') }
    r.watchAvailability((found) => { if (answered) return; answered = true; release(); ok(found) })
      .then((n) => { watch = n; if (answered) release() }, () => ok(true))
  })
  const cast = async (): Promise<string | null> => {
    if (!stream) return null
    if (stream.mode !== 'hls' || tele) return ask()
    if (!video.canPlayType(HLS_MIME)) return castRefusal('NotSupportedError')
    const p = stream
    if (!(await reachable(lectureApi.base + p.url))) return castRefusal('NotFoundError')
    if (gone || stream !== p) return null
    tele = true
    const loaded = new Promise<void>((ok) => video.addEventListener('loadedmetadata', () => ok(), { once: true }))
    await open(now(), !video.paused)
    if (gone || !stream) return null
    await loaded
    return gone ? null : ask()
  }
  if (remote && !natif) {
    for (const ev of ['connecting', 'connect', 'disconnect']) remote.addEventListener(ev, () => { if (!gone) h.onCast?.(remote.state) })
    remote.addEventListener('disconnect', () => {
      if (gone || !tele || stream?.mode !== 'hls') return
      tele = false
      void open(now(), !video.paused)
    })
    remote.watchAvailability(() => {}).then((n) => remote.cancelWatchAvailability(n).catch(() => {}), (e: unknown) => {
      if (e instanceof DOMException && e.name === 'NotSupportedError') throw e
    }).then(() => { if (!gone) h.onCast?.(remote.state) }, () => {})
  }
  video.addEventListener('canplay', () => { pistesActivables = true; showSubtitle() })
  video.addEventListener('loadedmetadata', () => {
    if (stream?.mode === 'direct' && video.videoWidth === 0) {
      debug.log('warn', 'lecteur', 'lecture directe sans piste vidéo décodable')
      repli('Cette vidéo ne peut pas être lue sur cet appareil.')
    } else if (stream?.mode === 'hls' && stream.video?.copy && video.videoWidth === 0) {
      debug.log('warn', 'lecteur', 'vidéo recopiée sans image décodable')
      repli('Cette vidéo ne peut pas être lue sur cet appareil.', true)
    }
  })
  video.addEventListener('timeupdate', () => {
    if (!distant && charge && video.currentTime > 0) position = absolute(video.currentTime, offset)
    if (stream && saveDue(savedAt, Date.now())) save()
  })
  video.addEventListener('pause', () => { if (stream && !video.seeking) save() })
  video.textTracks.addEventListener('change', showSubtitle)
  const leave = () => { if (stream) lectureApi.closeOnExit(stream.stream_id) }
  window.addEventListener('pagehide', leave)
  const enLecture = () => (distant ? distantLecture : panne ? lance : !video.paused)
  const vouloir = (v: boolean) => { lance = v; if (relance) h.onState(v ? 'buffering' : 'paused') }
  return {
    ...adapter,
    play: () => { vouloir(true); if (distant) natif?.commande('play'); else adapter.play() },
    pause: () => { vouloir(false); if (distant) natif?.commande('pause'); else adapter.pause() },
    state: () => (distant ? (distantFini ? 'ended' : distantLecture ? 'playing' : 'paused') : adapter.state()),
    ready: () => distant || adapter.ready!(),
    time: now,
    duration: total,
    buffered: () => adapter.buffered!().map(([a, b]): Range => [absolute(a, offset), absolute(b, offset)]),
    seek: (s) => {
      if (panne) { position = s; charge = false; video.pause(); return }
      const ready = Number.isFinite(video.duration) ? video.duration : 0
      if (stream?.mode === 'hls' && stream.offset !== undefined && (tele || distant || needsReopen(s, offset, ready))) { position = s; void open(s, enLecture()); return }
      if (distant) { position = s; natif?.commande('seek', Math.max(0, s - offset)); return }
      adapter.seek(Math.max(0, s - offset))
    },
    load: (r, start, play) => {
      save()
      ref = r
      position = start
      audio = 0
      sub = null
      audioPending = true
      subPending = true
      offset = 0
      quality = savedQuality(store())
      forceHls = false
      retried = false
      tele = false
      essais = 0
      panne = false
      charge = false
      duree = 0
      void open(start, play)
    },
    retry: () => { essais = 0; retried = false; void open(position, true) },
    setAudio: (n) => { audio = n; audioPending = false; void open(now(), enLecture()) },
    setSubtitle: (n) => { sub = n; subPending = false; showSubtitle(); if (distant && stream) void open(now(), distantLecture) },
    setQuality: (q) => { quality = q; saveQuality(store(), q); void open(now(), enLecture()) },
    setBuffer: (b) => { savePlayPrefs(store(), { buffer: b }); wake() },
    setWifiOnly: (on) => { savePlayPrefs(store(), { wifiOnly: on }); wake() },
    ...(natif ? { cast: versTele, choisirTele: natif.choisir, fermerTeles: natif.fermer } : remote ? { cast } : {}),
    destroy: () => { gone = true; suivre?.(); natif?.fermer(); if (distant) natif?.commande('stop'); clearTimeout(guet); clearTimeout(relance); unwatch?.(); window.removeEventListener('pagehide', leave); save(); close(); adapter.destroy(); void depot?.close(true); depot = undefined },
  }
}

// --- Twitch : iframe du lecteur, sans script ni postMessage documenté : seul le lancement est synchronisé ---

const twitchTime = (s: number) => `${Math.floor(s / 3600)}h${Math.floor(s / 60) % 60}m${Math.floor(s % 60)}s`
/** Twitch exige le domaine de la page dans `parent` (dans l'app PC et Android : celui du webview, à vérifier). */
const parent = () => location.hostname || 'localhost'

/** Adresse de l'iframe : rediffusion (`video`, au temps voulu), direct (`channel`) ou clip. */
export function twitchSrc(kind: 'vod' | 'live' | 'clip', ref: string, start: number, play: boolean, host = parent()): string {
  const common = `parent=${encodeURIComponent(host)}&autoplay=${play}`
  if (kind === 'clip') return `https://clips.twitch.tv/embed?clip=${encodeURIComponent(ref)}&${common}`
  if (kind === 'live') return `https://player.twitch.tv/?channel=${encodeURIComponent(ref)}&${common}`
  return `https://player.twitch.tv/?video=v${encodeURIComponent(ref)}&time=${twitchTime(start)}&${common}`
}

function twitch(kind: 'vod' | 'live' | 'clip'): Factory {
  return async (el, h) => {
    const f = document.createElement('iframe')
    f.allowFullscreen = true
    f.allow = 'autoplay; fullscreen'
    f.style.cssText = 'width:100%;height:100%;border:0'
    el.appendChild(f)
    let st: PState = 'unstarted'
    let playing = true
    f.addEventListener('load', () => { st = playing ? 'playing' : 'cued'; h.onState(st) })
    return {
      sync: 'start', canRate: false,
      load: (ref, start, play) => { st = 'unstarted'; playing = play; f.src = twitchSrc(kind, ref, start, play) },
      play() {}, pause() {}, seek() {}, time: () => 0, rate: () => 1, setRate() {},
      state: () => st,
      destroy: () => f.remove(),
    }
  }
}

// --- Vimeo : lecteur intégré piloté par postMessage (protocole de player.js, sans son script) ---

const VIMEO_ORIGIN = 'https://player.vimeo.com'
const VIMEO_EVENTS = ['play', 'playing', 'pause', 'ended', 'timeupdate', 'bufferstart', 'bufferend', 'seeked', 'error']

export interface VimeoInfo { event: string; time?: number; duration?: number; method?: string }

/** Évènement du lecteur Vimeo (`ready`, `timeupdate`, `play`…) ; une réponse à une méthode (`getDuration`) est rendue comme `method`. */
export function readVimeo(data: unknown): VimeoInfo | null {
  const m = parseMessage(data)
  if (!m) return null
  if (typeof m.event === 'string') {
    const i: VimeoInfo = { event: m.event }
    const x = objet(m.data)
    if (x) {
      if (num(x.seconds)) i.time = x.seconds
      if (num(x.duration)) i.duration = x.duration
      if (typeof x.method === 'string') i.method = x.method
    }
    return i
  }
  if (typeof m.method === 'string') return num(m.value) && m.method === 'getDuration' ? { event: 'duration', duration: m.value } : null
  return null
}

const vimeo: Factory = async (el, h) => {
  let st: PState = 'unstarted'
  let t = 0
  let d = 0
  let start = 0
  let autoplay = false
  const set = (s: PState) => { st = s; h.onState(s) }
  const frame = playerFrame(el, VIMEO_ORIGIN, (data) => {
    const i = readVimeo(data)
    if (!i) return
    if (i.time !== undefined) t = i.time
    if (i.duration !== undefined) d = i.duration
    switch (i.event) {
      case 'ready':
        for (const e of VIMEO_EVENTS) send('addEventListener', e)
        send('getDuration')
        if (start > 0) send('setCurrentTime', start)
        set('cued')
        if (autoplay) send('play')
        break
      case 'play': set('buffering'); break
      case 'playing': set('playing'); break
      case 'pause': set('paused'); break
      case 'bufferstart': set('buffering'); break
      case 'bufferend': case 'seeked': set(st === 'buffering' ? 'playing' : st); break
      case 'ended': set('ended'); break
      case 'error':
        if (i.method === 'play') set('paused')
        else if (!i.method) h.onError("Vimeo refuse la lecture de cette vidéo ici (privée ou intégration désactivée).")
        break
    }
  })
  const send = (method: string, value?: unknown) => frame.post(value === undefined ? { method } : { method, value })
  frame.f.addEventListener('load', () => send('ping'))
  return {
    sync: 'full', canRate: false,
    load: (ref, s, play) => {
      st = 'unstarted'
      t = start = s
      d = 0
      autoplay = play
      frame.f.src = `${VIMEO_ORIGIN}/video/${encodeURIComponent(ref)}?api=1&autoplay=0&playsinline=1&dnt=1`
    },
    play: () => send('play'), pause: () => send('pause'), seek: (s) => { t = s; send('setCurrentTime', s) },
    time: () => t, duration: () => d, rate: () => 1, setRate() {}, setVolume: (v) => send('setVolume', v / 100),
    state: () => st,
    destroy: () => frame.remove(),
  }
}

// --- Dailymotion : lecteur intégré piloté par postMessage ---

const dailymotion: Factory = async (el, h) => {
  const f = document.createElement('iframe')
  f.allowFullscreen = true
  f.allow = 'autoplay; fullscreen'
  f.style.cssText = 'width:100%;height:100%;border:0'
  el.appendChild(f)
  const origin = 'https://www.dailymotion.com'
  let st: PState = 'unstarted'
  let t = 0
  let d = 0
  let id = ''
  const send = (m: string) => f.contentWindow?.postMessage(m, origin)
  const set = (s: PState) => { st = s; h.onState(s) }
  const onMsg = (e: MessageEvent) => {
    if (e.origin !== origin || e.source !== f.contentWindow || typeof e.data !== 'string') return
    const q = new URLSearchParams(e.data)
    if (q.get('id') && id && q.get('id') !== id) return
    switch (q.get('event')) {
      case 'apiready': set('cued'); break
      case 'playing': case 'play': set('playing'); break
      case 'pause': set('paused'); break
      case 'waiting': case 'seeking': set('buffering'); break
      case 'seeked': set(st === 'buffering' ? 'playing' : st); break
      case 'end': set('ended'); break
      case 'timeupdate': t = Number(q.get('time')) || t; break
      case 'durationchange': d = Number(q.get('duration')) || d; break
      case 'error': h.onError('Dailymotion refuse la lecture de cette vidéo ici.'); break
    }
  }
  addEventListener('message', onMsg)
  return {
    sync: 'full', canRate: false,
    load: (ref, start, play) => {
      id = Math.random().toString(36).slice(2)
      t = start
      st = 'unstarted'
      f.src = `${origin}/embed/video/${encodeURIComponent(ref)}?api=postMessage&id=${id}&autoplay=${play ? 1 : 0}&start=${Math.floor(start)}&origin=${encodeURIComponent(location.origin)}&queue-enable=0&sharing-enable=0`
    },
    play: () => send('play'), pause: () => send('pause'), seek: (s) => { t = s; send(`seek=${s}`) },
    time: () => t, duration: () => d, rate: () => 1, setRate() {},
    state: () => st,
    destroy: () => { removeEventListener('message', onMsg); f.remove() },
  }
}

export const providers: Record<string, Factory> = {
  youtube, file, film, page: file, vimeo, dailymotion, twitch_vod: twitch('vod'), twitch_live: twitch('live'), twitch_clip: twitch('clip'),
}
