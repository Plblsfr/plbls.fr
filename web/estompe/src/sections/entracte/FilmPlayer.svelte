<script lang="ts">
  import { onMount } from 'svelte'
  import { filmsApi, requestAt } from '../../lib/api'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { platform } from '../../lib/platform'
  import { notify } from '../../lib/ui'
  import { medias } from '../../lib/medias'
  import Icon from '../../components/Icon.svelte'
  import Lecteur from '../../components/Lecteur.svelte'
  import { RACCOURCIS } from '../../lib/lecteur'
  import WatchPicker from '../../blocks/regarder-ensemble/WatchPicker.svelte'
  import { providers, type Adapter, type PState } from '../../blocks/regarder-ensemble/providers'
  import { atCredits, AUDIO_PREFS, BUFFER_PREFS, clock, episodeAfter, fullTitle, inIntro, pickAudio, pickSubtitle, playPrefs, QUALITY_LABEL, resumeAt, savePlayPrefs, seasonAfter, SUBTITLE_PREFS, trackName, type AudioPref, type BufferPref, type CastState, type FilmDetail, type FilmItem, type FilmTracks, type Range, type SubtitlePref } from './films'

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
  let picker = $state(false)
  let error = $state('')
  let cast = $state<CastState | null>(null)
  let next = $state<FilmItem | null>(null)

  const playing = $derived(st === 'playing' || st === 'buffering')
  const back = $derived(item?.series_id ? hrefs.films('item', item.series_id) : hrefs.films('item', id))
  const toggle = () => (playing ? player?.pause() : player?.play())
  const seek = (s: number) => { player?.seek(s); position = s }
  const intro = $derived(tracks?.intro ?? null)
  const skippable = $derived(!error && inIntro(position, intro))
  const skip = () => {
    if (!intro || !skippable) return
    seek(intro.fin)
    void requestAt<void>(filmsApi.base, 'POST', `/titles/${encodeURIComponent(id)}/intro-skipped`).catch(() => {})
  }
  const nextDue = $derived(!!next && !error && (st === 'ended' || atCredits(position, duration, tracks?.outro)))
  const playNext = () => {
    if (!next) return
    void filmsApi.outroSkipped(id).catch(() => {})
    router.go(hrefs.films('watch', next.id))
  }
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

  $effect(() => { const v = muted ? 0 : volume; player?.setVolume?.(v) })

  onMount(() => {
    let gone = false
    let poll: ReturnType<typeof setInterval> | undefined
    void (async () => {
      const a = await providers.film(host!, {
        onState: (s) => { if (s === 'playing' && st !== 'playing' && st !== 'buffering') medias.demarre('film'); st = s; if (s === 'playing') error = '' },
        onError: (m) => { error = m },
        onTracks: (t) => { tracks = t; audioVoulu = null },
        onCast: (s) => { cast = s },
      })
      if (gone) { a.destroy(); return }
      player = a
      poll = setInterval(() => { position = a.time(); duration = a.duration?.() || item?.duration || 0; buffered = a.buffered?.() ?? [] }, 500)
    })().catch((e) => { if (!gone) notify.error(e, 'La lecture n’a pas pu démarrer'); error = 'La lecture n’a pas pu démarrer.' })
    return () => { gone = true; clearInterval(poll); player?.destroy(); player = null }
  })

  $effect(() => {
    const wanted = id
    const a = player
    if (!a) return
    let gone = false
    item = null
    tracks = null
    next = null
    error = ''
    st = 'unstarted'
    position = 0
    duration = 0
    buffered = []
    panel = false
    void (async () => {
      const it = await filmsApi.item(wanted)
      if (gone) return
      item = it
      a.load(wanted, resumeAt(it), true)
      const n = await findNext(it).catch(() => null)
      if (!gone) next = n
    })().catch((e) => { if (!gone) { notify.error(e, 'La lecture n’a pas pu démarrer'); error = 'La lecture n’a pas pu démarrer.' } })
    return () => { gone = true }
  })
</script>

{#snippet haut()}
  <a class="lecteur-btn" href={back} aria-label="Fermer le lecteur"><Icon name="x" size={22} /></a>
  <div class="grow film-player-title"><strong class="truncate">{item ? fullTitle(item) : ''}</strong><span class="film-player-sub">Regarder seul</span></div>
  {#if item && app.phase === 'ready' && app.cinemaOn}<button class="plbls-button v-rose film-to-voice" onclick={() => (picker = true)}><Icon name="film" size={18} /> Continuer au cinéma à {clock(position)}</button>{/if}
{/snippet}
{#snippet calques()}
  {#if error}
    <div class="lecteur-msg plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__corps">{error}</p></div>
  {/if}
  {#if cast === 'connected' && !error}
    <div class="lecteur-msg film-cast" role="status"><Icon name="diffuser" size={18} /> Diffusion sur un autre appareil</div>
  {/if}
  {#if skippable && !panel}
    <button class="plbls-button lecteur-saut" onclick={skip} title="S" aria-keyshortcuts="S"><Icon name="suivant" size={16} /> Passer l’intro</button>
  {:else if nextDue && next && !panel}
    <button class="plbls-button lecteur-saut" onclick={playNext} title={fullTitle(next)}><Icon name="suivant" size={16} /> Épisode suivant</button>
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
        <label class="film-pref-check"><input type="checkbox" checked={wifiOnly} onchange={(e) => preferWifi(e.currentTarget.checked)} /> Préchargement long en Wi-Fi seulement</label>
      {/if}
      <p class="film-pref-note">Garde la suite du film sur cet appareil jusqu'à la fermeture du titre. Sans effet quand le fichier est lu tel quel : le navigateur décide alors seul.</p>
    </section>
  {/if}
{/snippet}
{#snippet options()}
  {#if tracks}<button class="lecteur-pastille" aria-expanded={panel} onclick={() => (panel = !panel)}><Icon name="bulle" size={16} /> {tracks.qualities && tracks.qualities.length > 1 ? 'Audio, sous-titres, qualité' : 'Audio et sous-titres'}</button>{/if}
  {#if cast && player?.cast}<button class="lecteur-btn" onclick={diffuser} aria-label={cast === 'disconnected' ? 'Diffuser sur une télé' : 'Diffusion en cours, changer d’appareil'} aria-pressed={cast !== 'disconnected'}><Icon name="diffuser" size={20} /></button>{/if}
{/snippet}
<Lecteur classe="film-player" label="Lecteur" lecture={playing} {position} duree={duration} tampon={buffered} bind:volume bind:muet={muted} onson={setSound}
  ontoggle={toggle} onseek={seek} onsaut={skip} sautable={skippable} sauts avance raccourcis={!!player && !picker} globaux={RACCOURCIS}
  garder={cast === 'connected' || panel || picker} centre={error ? null : !playing && item ? 'lecture' : st === 'buffering' ? 'chargement' : null}
  {haut} {calques} {options}>
  <div class="watch-video" bind:this={host}></div>
</Lecteur>
{#if picker}
  <WatchPicker links={[`film:${id}`]} kind="cinema" position={position} onclose={() => (picker = false)} />
{/if}
