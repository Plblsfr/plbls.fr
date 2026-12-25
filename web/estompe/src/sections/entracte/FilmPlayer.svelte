<script lang="ts">
  import { Icon, Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import { filmsApi, requestAt } from '../../lib/api'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { platform } from '../../lib/platform'
  import { fermableParRetour } from '../../lib/retour'
  import { notify } from '../../lib/ui'
  import Lecteur from '../../components/Lecteur.svelte'
  import { RACCOURCIS } from '../../lib/lecteur'
  import { seanceDuFilm } from '../../blocks/videos/seance'
  import WatchPicker from '../../blocks/regarder-ensemble/WatchPicker.svelte'
  import { providers, type Adapter, type PState } from '../../blocks/regarder-ensemble/providers'
  import { atCredits, AUDIO_PREFS, BUFFER_PREFS, episodeAfter, fullTitle, inIntro, NEXT_COUNTDOWN, pickAudio, pickSubtitle, playError, playPrefs, QUALITY_LABEL, resumeAt, RETRY_DELAYS, retryMessage, savePlayPrefs, seasonAfter, SUBTITLE_PREFS, trackName, transientFailure, type AudioPref, type BufferPref, type CastState, type FilmDetail, type FilmItem, type FilmTracks, type Range, type SubtitlePref } from './films'

  let { id }: { id: string } = $props()

  let host = $state<HTMLElement>()
  let item = $state<FilmDetail | null>(null)
  let player = $state.raw<Adapter | null>(null)
  let st = $state<PState>('unstarted')
  let position = $state(0)
  let duration = $state(0)
  let buffered = $state.raw<Range[]>([])
  const store = () => { try { return localStorage } catch { return null } }
  const saved = playPrefs(store())
  let volume = $state(saved.volume)
  let muted = $state(saved.muted)
  let audioPref = $state<AudioPref>(saved.audio)
  let subtitlePref = $state<SubtitlePref>(saved.subtitles)
  let bufferPref = $state<BufferPref>(saved.buffer)
  let wifiOnly = $state(saved.wifiOnly)
  const reseauConnu = (platform.network?.kind() ?? 'unknown') !== 'unknown'
  let tracks = $state<FilmTracks | null>(null)
  let audioVoulu: number | null = null
  let panel = $state(false)
  $effect(() => { if (panel) return fermableParRetour(() => (panel = false)) })
  let picker = $state(false)
  const seance = $derived(seanceDuFilm([id]))
  let error = $state('')
  let reprise = $state('')
  let rechargement = $state(0)
  let cast = $state<CastState | null>(null)
  let next = $state<FilmItem | null>(null)
  let autoNext = $state(saved.autoNext)
  let enchainementAnnule = $state(false)
  let compte = $state<number | null>(null)

  const playing = $derived(st === 'playing' || st === 'buffering')
  const back = $derived(item?.series_id ? hrefs.films('item', item.series_id) : hrefs.films('item', id))
  const reessayer = () => {
    error = ''
    if (!player) location.reload()
    else if (item) player.retry?.()
    else rechargement++
  }
  const toggle = () => (error ? reessayer() : playing ? player?.pause() : player?.play())
  const seek = (s: number) => { player?.seek(s); position = s }
  const intro = $derived(tracks?.intro ?? null)
  const skippable = $derived(!error && !reprise && inIntro(position, intro))
  const skip = () => {
    if (!intro || !skippable) return
    seek(intro.fin)
    void requestAt<void>(filmsApi.base, 'POST', `/titles/${encodeURIComponent(id)}/intro-skipped`).catch(() => {})
  }
  const nextDue = $derived(!!next && !error && !reprise && (st === 'ended' || atCredits(position, duration, tracks?.outro)))
  const ouvrirSuivant = () => { if (next) router.go(hrefs.films('watch', next.id)) }
  const playNext = () => {
    if (!next) return
    void filmsApi.outroSkipped(id).catch(() => {})
    ouvrirSuivant()
  }
  const enchainable = $derived(!!next && autoNext && !enchainementAnnule && !error && !reprise && !panel && !picker && (cast ?? 'disconnected') === 'disconnected' && (st === 'ended' || inIntro(position, tracks?.outro)))
  const decompte = $derived(enchainable && (st === 'ended' || st === 'playing'))
  $effect(() => { if (!enchainable) compte = null })
  $effect(() => {
    if (!decompte) return
    let reste = untrack(() => compte) ?? NEXT_COUNTDOWN
    compte = reste
    const t = setInterval(() => {
      compte = --reste
      if (reste > 0) return
      clearInterval(t)
      ouvrirSuivant()
    }, 1000)
    return () => clearInterval(t)
  })
  const findNext = async (it: FilmDetail): Promise<FilmItem | null> => {
    if (it.kind !== 'episode' || !it.series_id || it.season == null) return null
    const seasons = (await filmsApi.seasons(it.series_id)).items
    const current = seasons.find((s) => s.season === it.season)
    const after = current ? episodeAfter((await filmsApi.episodes(current.id)).items, it.id) : undefined
    if (after) return after
    const season = seasonAfter(seasons, it.season)
    return (season && (await filmsApi.episodes(season.id)).items.find((e) => e.available !== false)) || null
  }
  const diffuser = async () => { const m = await player?.cast?.(); if (m) notify.fail(m) }

  const setSound = (v: number, m: boolean) => savePlayPrefs(store(), { volume: v, muted: m })

  const applySubtitle = (audioN: number) => {
    if (!tracks) return
    const subN = pickSubtitle(tracks.subtitles, subtitlePref, tracks.audio.find((a) => a.n === audioN))
    player?.setSubtitle?.(subN)
    tracks = { ...tracks, subN }
  }
  const preferAudio = (pref: AudioPref) => {
    audioPref = pref
    savePlayPrefs(store(), { audio: pref })
    if (!tracks) return
    const n = pickAudio(tracks.audio, pref)
    if (n === tracks.audioN) return
    if (subtitlePref === 'forced') applySubtitle(n)
    audioVoulu = n
    player?.setAudio?.(n)
  }
  const preferSubtitle = (pref: SubtitlePref) => {
    subtitlePref = pref
    savePlayPrefs(store(), { subtitles: pref })
    if (tracks) applySubtitle(audioVoulu ?? tracks.audioN)
  }

  const preferBuffer = (pref: BufferPref) => {
    bufferPref = pref
    savePlayPrefs(store(), { buffer: pref })
    player?.setBuffer?.(pref)
  }
  const preferWifi = (on: boolean) => {
    wifiOnly = on
    savePlayPrefs(store(), { wifiOnly: on })
    player?.setWifiOnly?.(on)
  }

  const preferNext = (on: boolean) => {
    autoNext = on
    savePlayPrefs(store(), { autoNext: on })
  }

  $effect(() => { const v = muted ? 0 : volume; player?.setVolume?.(v) })

  onMount(() => {
    let gone = false
    let poll: ReturnType<typeof setInterval> | undefined
    void (async () => {
      const a = await providers.film(host!, {
        onState: (s) => { st = s; if (s === 'playing') error = '' },
        onError: (m) => { error = m; reprise = ''; player?.pause() },
        onRetry: (m) => { error = ''; reprise = m },
        onTracks: (t) => { tracks = t; audioVoulu = null; error = ''; reprise = '' },
        onCast: (s) => { cast = s },
      })
      if (gone) { a.destroy(); return }
      player = a
      poll = setInterval(() => { position = a.time(); duration = a.duration?.() || item?.duration || 0; buffered = a.buffered?.() ?? [] }, 500)
    })().catch((e) => { error = playError(e) })
    return () => { gone = true; clearInterval(poll); player?.destroy(); player = null }
  })

  $effect(() => {
    const wanted = id
    const a = player
    void rechargement
    if (!a) return
    let gone = false
    let relance: ReturnType<typeof setTimeout> | undefined
    if (untrack(() => st) !== 'unstarted') a.pause()
    item = null
    tracks = null
    next = null
    enchainementAnnule = false
    error = ''
    reprise = ''
    st = 'unstarted'
    position = 0
    duration = 0
    buffered = []
    panel = false
    const ouvrir = (essai: number) => void (async () => {
      const it = await filmsApi.item(wanted)
      if (gone) return
      item = it
      reprise = ''
      a.load(wanted, resumeAt(it), true)
      const n = await findNext(it).catch(() => null)
      if (!gone) next = n
    })().catch((e) => {
      if (gone) return
      const delai = RETRY_DELAYS[essai]
      if (delai === undefined || !transientFailure(e)) { reprise = ''; error = playError(e); return }
      reprise = retryMessage(e)
      relance = setTimeout(() => ouvrir(essai + 1), delai)
    })
    ouvrir(0)
    return () => { gone = true; clearTimeout(relance) }
  })
</script>

{#snippet haut()}
  <a class="lecteur-btn" href={back} aria-label="Fermer le lecteur"><Icon name="x" size={22} /></a>
  <div class="grow film-player-title"><strong class="v-ell">{item ? fullTitle(item) : ''}</strong><span class="film-player-sub">Regarder seul</span></div>
  {#if item && app.phase === 'ready' && app.cinemaOn}<Bouton variante="contour" class="film-to-voice" onclick={() => (picker = true)}><Icon name="film" size={18} /> {seance.libelle}</Bouton>{/if}
{/snippet}
{#snippet calques()}
  {#if error}
    <div class="lecteur-msg plbls-alert plbls-alert--erreur" role="alert">
      <p class="plbls-alert__corps">{error}</p>
      <div class="film-erreur-actions">
        <Bouton compact onclick={reessayer}>Réessayer</Bouton>
        <a class="plbls-button plbls-button--compact plbls-button--contour" href={back}>Retour à la fiche</a>
      </div>
    </div>
  {:else if reprise}
    <div class="lecteur-msg watch-wait plbls-alert" role="status"><span class="plbls-spinner plbls-spinner--sm" aria-hidden="true"></span><p class="plbls-alert__corps">{reprise}</p></div>
  {/if}
  {#if cast === 'connected' && !error}
    <div class="lecteur-msg film-cast" role="status"><Icon name="diffuser" size={18} /> Diffusion sur un autre appareil</div>
  {/if}
  {#if skippable && !panel}
    <Bouton class="lecteur-saut" onclick={skip} title="S" aria-keyshortcuts="S"><Icon name="suivant" size={16} /> Passer l’intro</Bouton>
  {:else if compte !== null && next}
    <div class="lecteur-saut film-suite" role="group" aria-label="Épisode suivant">
      <span class="v-sr" role="status">Épisode suivant dans {NEXT_COUNTDOWN} secondes : {fullTitle(next)}</span>
      <p aria-hidden="true"><strong>Épisode suivant dans {compte} s</strong><span class="v-ell">{fullTitle(next)}</span></p>
      <div class="film-suite-actions">
        <Bouton variante="rose" onclick={playNext}>Lire maintenant</Bouton>
        <button class="lecteur-pastille" onclick={() => (enchainementAnnule = true)}>Annuler</button>
      </div>
    </div>
  {:else if nextDue && next && !panel}
    <Bouton class="lecteur-saut" onclick={playNext} title={fullTitle(next)}><Icon name="suivant" size={16} /> Épisode suivant</Bouton>
  {/if}
  {#if panel && tracks}
    <section class="film-tracks-panel" aria-label="Pistes">
      <div class="film-mh">Audio</div>
      {#each tracks.audio as a (a.n)}
        <button class="film-track" aria-pressed={a.n === tracks.audioN} onclick={() => player?.setAudio?.(a.n)}>{trackName(a)}</button>
      {/each}
      <div class="film-mh">Sous-titres</div>
      <button class="film-track" aria-pressed={tracks.subN === null} onclick={() => { player?.setSubtitle?.(null); tracks = { ...tracks!, subN: null } }}>Aucun</button>
      {#each tracks.subtitles as t (t.n)}
        <button class="film-track" aria-pressed={t.n === tracks.subN} onclick={() => { player?.setSubtitle?.(t.n); tracks = { ...tracks!, subN: t.n } }}>{trackName(t)}</button>
      {/each}
      {#if tracks.qualities && tracks.qualities.length > 1}
        <div class="film-mh">Qualité</div>
        {#each tracks.qualities as q (q)}
          <button class="film-track" aria-pressed={q === tracks.quality} onclick={() => player?.setQuality?.(q)}>{QUALITY_LABEL[q]}</button>
        {/each}
      {/if}
      <div class="film-mh">Par défaut, pour tous les titres</div>
      <div class="film-pref">
        <label for="film-pref-audio">Audio</label>
        <select id="film-pref-audio" value={audioPref} onchange={(e) => preferAudio(e.currentTarget.value as AudioPref)}>
          {#each AUDIO_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
        </select>
      </div>
      <div class="film-pref">
        <label for="film-pref-sous-titres">Sous-titres</label>
        <select id="film-pref-sous-titres" value={subtitlePref} onchange={(e) => preferSubtitle(e.currentTarget.value as SubtitlePref)}>
          {#each SUBTITLE_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
        </select>
      </div>
      <div class="film-pref">
        <label for="film-pref-prechargement">Préchargement</label>
        <select id="film-pref-prechargement" value={bufferPref} onchange={(e) => preferBuffer(e.currentTarget.value as BufferPref)}>
          {#each BUFFER_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
        </select>
      </div>
      {#if reseauConnu}
        <Interrupteur class="film-pref-check" checked={wifiOnly} onchange={preferWifi}>Préchargement long en Wi-Fi seulement</Interrupteur>
      {/if}
      <p class="film-pref-note">Garde la suite du film sur cet appareil jusqu'à la fermeture du titre. Sans effet quand le fichier est lu tel quel : le navigateur décide alors seul.</p>
      <Interrupteur class="film-pref-check" checked={autoNext} onchange={preferNext}>Enchaîner les épisodes</Interrupteur>
    </section>
  {/if}
{/snippet}
{#snippet options()}
  {#if tracks}<button class="lecteur-pastille" aria-expanded={panel} onclick={() => (panel = !panel)}><Icon name="bulle" size={16} /> {tracks.qualities && tracks.qualities.length > 1 ? 'Audio, sous-titres, qualité' : 'Audio et sous-titres'}</button>{/if}
  {#if cast && player?.cast}<button class="lecteur-btn" onclick={diffuser} aria-label={cast === 'disconnected' ? 'Diffuser sur une télé' : 'Diffusion en cours, changer d’appareil'} aria-pressed={cast !== 'disconnected'}><Icon name="diffuser" size={20} /></button>{/if}
{/snippet}
<Lecteur classe="film-player" label="Lecteur" lecture={playing} {position} duree={duration} tampon={buffered} bind:volume bind:muet={muted} onson={setSound}
  ontoggle={toggle} onseek={seek} onsaut={skip} sautable={skippable} sauts avance raccourcis={!!player && !picker} globaux={RACCOURCIS}
  garder={cast === 'connected' || panel || picker} centre={error || reprise ? null : !playing && item ? 'lecture' : st === 'buffering' ? 'chargement' : null}
  {haut} {calques} {options}>
  <div class="watch-video" bind:this={host}></div>
</Lecteur>
{#if picker}
  <WatchPicker links={[`film:${id}`]} kind="cinema" position={position} onclose={() => (picker = false)} />
{/if}
