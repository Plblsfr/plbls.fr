<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import { onMount, tick, untrack } from 'svelte'
  import { requestAt } from '../../socle/http'
  import { filmsApi } from './api'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { platform } from '../../socle/lib/platform'
  import { fermableParRetour } from '../../socle/lib/retour'
  import { notify } from '../../socle/lib/ui'
  import ChoixTele from './ChoixTele.svelte'
  import Lecteur from '../../socle/components/Lecteur.svelte'
  import { RACCOURCIS } from '../../socle/lib/lecteur'
  import { messagerie } from '../../socle/messagerie'
  import { providers, type Adapter, type PState } from '../../socle/lecture/providers'
  import { cleBadge, etiquetteBadge, type FilmBadge } from './badges'
  import { atCredits, episodeAfter, fullTitle, inIntro, NEXT_COUNTDOWN, playError, playPrefs, QUALITY_LABEL, resumeAt, RETRY_DELAYS, retryMessage, savePlayPrefs, seasonAfter, trackNames, transientFailure, type CastState, type CastTele, type FilmDetail, type FilmItem, type FilmTracks, type Range, type SubtitlePref } from './films'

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
  let tracks = $state<FilmTracks | null>(null)
  let panel = $state(false)
  let panneau = $state<HTMLElement>()
  let ouvrePistes = $state<HTMLButtonElement>()
  const fermerPistes = () => { panel = false; ouvrePistes?.focus() }
  $effect(() => {
    if (!panel) return
    void tick().then(() => panneau?.querySelector<HTMLElement>('[aria-pressed="true"]')?.focus())
    return fermableParRetour(() => (panel = false))
  })
  const echap = (e: KeyboardEvent) => {
    if (!panel || e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    fermerPistes()
  }
  const choisirSousTitre = (n: number | null) => { player?.setSubtitle?.(n); if (tracks) tracks = { ...tracks, subN: n } }
  const nomsAudio = $derived(tracks ? trackNames(tracks.audio) : [])
  const nomsSousTitres = $derived(tracks ? trackNames(tracks.subtitles) : [])
  let picker = $state(false)
  const cinema = messagerie()?.cinema
  const seance = $derived(cinema?.ouvert() ? cinema.seance([id]) : undefined)
  let error = $state('')
  let reprise = $state('')
  let rechargement = $state(0)
  let cast = $state<CastState | null>(null)
  let teles = $state.raw<CastTele[] | null>(null)
  let next = $state<FilmItem | null>(null)
  const autoNext = saved.autoNext
  let enchainementAnnule = $state(false)
  let compte = $state<number | null>(null)

  const playing = $derived(st === 'playing' || st === 'buffering')
  const back = $derived(item?.series_id ? hrefFilms('item', item.series_id) : hrefFilms('item', id))
  const reessayer = () => {
    error = ''
    if (!player) location.reload()
    else if (item) player.retry?.()
    else rechargement++
  }
  const toggle = () => (error ? reessayer() : playing ? player?.pause() : player?.play())
  const cliquerImage = (e: MouseEvent) => { if ((e as PointerEvent).pointerType === 'mouse' && item) toggle() }
  const seek = (s: number) => { player?.seek(s); position = s }
  const intro = $derived(tracks?.intro ?? null)
  const skippable = $derived(!error && !reprise && inIntro(position, intro))
  const skip = () => {
    if (!intro || !skippable) return
    seek(intro.fin)
    void requestAt<void>(filmsApi.base, 'POST', `/titles/${encodeURIComponent(id)}/intro-skipped`).catch(() => {})
  }
  const nextDue = $derived(!!next && !error && !reprise && (st === 'ended' || atCredits(position, duration, tracks?.outro)))
  const ouvrirSuivant = () => { if (next) router.go(hrefFilms('watch', next.id), { fermer: false }) }
  const playNext = () => {
    if (!next) return
    void filmsApi.outroSkipped(id).catch(() => {})
    ouvrirSuivant()
  }
  const enchainable = $derived(!!next && autoNext && !enchainementAnnule && !error && !reprise && !panel && !picker && !teles && (cast ?? 'disconnected') === 'disconnected' && (st === 'ended' || inIntro(position, tracks?.outro)))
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
  const fini = $derived(st === 'ended' && !!item && !next && !error && !reprise)
  let badge = $state<FilmBadge | null>(null)
  $effect(() => {
    badge = null
    const titre = item
    if (!fini || !titre) return
    let parti = false
    const delai = setTimeout(async () => {
      const liste = await filmsApi.badges().then((r) => r.items).catch(() => [])
      const recent = Date.now() - 600_000
      if (!parti) badge = liste.find((b) => (b.title_id === titre.id || b.title_id === titre.series_id) && new Date(b.obtained_at).getTime() > recent) ?? null
    }, 1500)
    return () => { parti = true; clearTimeout(delai) }
  })
  const revoir = () => { seek(0); player?.play() }
  const diffuser = async () => { panel = false; const m = await player?.cast?.(); if (m) notify.fail(m) }

  const setSound = (v: number, m: boolean) => savePlayPrefs(store(), { volume: v, muted: m })

  $effect(() => { const v = muted ? 0 : volume; player?.setVolume?.(v) })

  onMount(() => {
    let gone = false
    let poll: ReturnType<typeof setInterval> | undefined
    void (async () => {
      const a = await providers.film(host!, {
        onState: (s) => { st = s; if (s === 'playing') error = '' },
        onError: (m) => { error = m; reprise = ''; player?.pause() },
        onRetry: (m) => { error = ''; reprise = m },
        onTracks: (t) => { tracks = t; error = ''; reprise = '' },
        onCast: (s) => { cast = s },
        onTeles: (t) => { teles = t },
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
  {#if item && seance}<Bouton variante="contour" class="film-to-voice" onclick={() => (picker = true)}><Icon name="film" size={18} /> {seance.libelle}</Bouton>{/if}
{/snippet}
<svelte:window onkeydowncapture={echap} />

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
  {#if fini}
    <div class="lecteur-saut film-suite film-fin" role="group" aria-label="Fin">
      <p role="status"><strong>Terminé.</strong>{#if badge}<a class="film-fin-badge" href={hrefFilms('badge', cleBadge(badge))}><Icon name="medaille" size={16} /> Nouveau badge : {etiquetteBadge(badge)}</a>{/if}</p>
      <div class="film-suite-actions">
        <a class="plbls-button plbls-button--rose" href={hrefFilms()}>Retour aux films</a>
        <button class="lecteur-pastille" onclick={revoir}>Revoir</button>
      </div>
    </div>
  {:else if skippable && !panel}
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
    <button class="film-tracks-voile" tabindex="-1" aria-label="Fermer les pistes" onclick={fermerPistes}></button>
    <section class="film-tracks-panel" aria-label="Pistes" bind:this={panneau}>
      <div class="film-tracks-tete">
        <strong>{tracks.qualities && tracks.qualities.length > 1 ? 'Audio, sous-titres, qualité' : 'Audio et sous-titres'}</strong>
        <button class="lecteur-btn" aria-label="Fermer" onclick={fermerPistes}><Icon name="x" size={20} /></button>
      </div>
      <div class="film-tracks-corps">
        <div class="film-tracks-cols">
          <div class="film-tracks-col" role="group" aria-label="Audio">
            <div class="film-mh" aria-hidden="true">Audio</div>
            {#each tracks.audio as a, i (a.n)}
              <button class="film-track" aria-pressed={a.n === tracks.audioN} onclick={() => player?.setAudio?.(a.n)}>{nomsAudio[i]}</button>
            {/each}
          </div>
          <div class="film-tracks-col" role="group" aria-label="Sous-titres">
            <div class="film-mh" aria-hidden="true">Sous-titres</div>
            <button class="film-track" aria-pressed={tracks.subN === null} onclick={() => choisirSousTitre(null)}>Aucun</button>
            {#each tracks.subtitles as t, i (t.n)}
              <button class="film-track" aria-pressed={t.n === tracks.subN} onclick={() => choisirSousTitre(t.n)}>{nomsSousTitres[i]}</button>
            {/each}
          </div>
        </div>
        {#if tracks.qualities && tracks.qualities.length > 1}
          <div role="group" aria-label="Qualité">
            <div class="film-mh" aria-hidden="true">Qualité</div>
            <div class="film-tracks-qualites">
              {#each tracks.qualities as q (q)}
                <button class="film-track" aria-pressed={q === tracks.quality} onclick={() => player?.setQuality?.(q)}>{QUALITY_LABEL[q]}</button>
              {/each}
            </div>
          </div>
        {/if}
        <a class="film-tracks-reglages" href={hrefFilms('reglages')}><Icon name="reglages" size={14} /> Choisir mes réglages par défaut</a>
      </div>
    </section>
  {/if}
  {#if teles}<ChoixTele {teles} connexion={cast === 'connecting'} onchoisir={(t) => player?.choisirTele?.(t)} onfermer={() => player?.fermerTeles?.()} />{/if}
{/snippet}
{#snippet options()}
  {#if tracks}<button class="lecteur-pastille" bind:this={ouvrePistes} aria-expanded={panel} onclick={() => (panel = !panel)}><Icon name="bulle" size={16} /> {tracks.qualities && tracks.qualities.length > 1 ? 'Audio, sous-titres, qualité' : 'Audio et sous-titres'}</button>{/if}
  {#if cast && player?.cast}<button class="lecteur-btn" onclick={diffuser} aria-label={cast === 'disconnected' ? 'Diffuser sur une télé' : 'Diffusion en cours, changer d’appareil'} aria-pressed={cast !== 'disconnected'}><Icon name="diffuser" size={20} /></button>{/if}
{/snippet}
<Lecteur classe="film-player" label="Lecteur" lecture={playing} {position} duree={duration} tampon={buffered} bind:volume bind:muet={muted} onson={setSound}
  ontoggle={toggle} onseek={seek} onsaut={skip} sautable={skippable} sauts raccourcis={!!player && !picker && !teles} globaux={RACCOURCIS}
  garder={cast === 'connected' || panel || picker || !!teles} centre={error || reprise || fini ? null : !playing && item ? 'lecture' : st === 'buffering' ? 'chargement' : null}
  {haut} {calques} {options}>
  <div class="watch-video" role="presentation" bind:this={host} onclick={cliquerImage}></div>
</Lecteur>
{#if picker && cinema}
  <cinema.Fenetre links={[`film:${id}`]} kind="cinema" position={position} onclose={() => (picker = false)} />
{/if}
