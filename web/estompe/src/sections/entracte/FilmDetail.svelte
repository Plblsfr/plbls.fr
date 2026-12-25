<script lang="ts">
  import { Icon, Loader, Etiquette, Segments, Bouton, BoutonIcone } from '@plbls/ui-svelte'
  import { ApiError, filmsApi } from '../../lib/api'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import WatchPicker from '../../blocks/regarder-ensemble/WatchPicker.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import FilmDownload from './FilmDownload.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefRecherche } from './entracte'
  import { films } from './films.svelte'
  import { imageSubtitles, markedProgress, percent, pickEpisode, remaining, resumeAt, shortDuration, trackName, type FilmDetail, type FilmItem } from './films'

  let { id }: { id: string } = $props()

  let item = $state<FilmDetail | null>(null)
  let seasons = $state<{ season: FilmItem; episodes: FilmItem[] }[]>([])
  const saison = $derived(router.parametre('saison'))
  let courante = $state(0)
  const shown = $derived(saison && Number(saison) < seasons.length ? Number(saison) : courante)
  let picker = $state(false)
  let failed = $state(false)

  const episodes = $derived(seasons[shown]?.episodes ?? [])
  const tous = $derived(seasons.flatMap((s) => s.episodes))
  const next = $derived(pickEpisode(tous))
  const play = $derived(item?.kind === 'series' ? next : item && item.available !== false ? item : undefined)
  const cinema = $derived(app.phase === 'ready' && app.cinemaOn)
  const telecharger = $derived(!!app.entracteMe?.permissions.download)
  const started = $derived(!!play && resumeAt(play) > 0)
  const prog = $derived(play?.progress && !play.progress.seen ? play.progress : null)
  const short = (e: FilmItem) => (e.season != null && e.episode != null ? `S${e.season}E${e.episode}` : '')
  const vus = $derived(episodes.filter((e) => e.progress?.seen).length)
  const retour = $derived(item?.kind === 'series' ? { href: hrefs.films('series'), label: 'Séries' } : item?.kind === 'movie' ? { href: hrefs.films('movies'), label: 'Films' } : { href: hrefs.films(), label: 'Bibliothèque' })
  const serieVue = $derived(tous.length > 0 && tous.every((e) => e.progress?.seen))
  const saisonVue = $derived(episodes.length > 0 && vus === episodes.length)
  let envoi = false
  async function marquer(cible: string, titres: FilmItem[], vu: boolean) {
    if (envoi) return
    envoi = true
    const avant = titres.map((t) => t.progress)
    for (const t of titres) t.progress = markedProgress(t, vu)
    try {
      await filmsApi.markSeen(cible, vu)
      void films.relire().catch(() => {})
    } catch (e) {
      titres.forEach((t, i) => { t.progress = avant[i] })
      notify.error(e, vu ? 'Le titre n’a pas pu être marqué comme vu' : 'Le titre n’a pas pu être marqué comme non vu')
    } finally { envoi = false }
  }
  function demander() {
    if (!item) return
    router.go(hrefRecherche(item.title))
  }
  const facts = $derived(item ? [item.kind === 'series' ? 'Série' : '', item.kind === 'series' && seasons.length ? `${seasons.length} saison${seasons.length > 1 ? 's' : ''}` : '', item.year, item.duration ? shortDuration(item.duration) : '', ...item.genres.slice(0, 3)].filter(Boolean).join(' · ') : '')

  $effect(() => {
    const wanted = id
    let gone = false
    item = null
    seasons = []
    failed = false
    void (async () => {
      const it = await filmsApi.item(wanted)
      const list = it.kind === 'series'
        ? await Promise.all((await filmsApi.seasons(wanted)).items.map(async (season) => ({ season, episodes: (await filmsApi.episodes(season.id)).items })))
        : []
      if (gone) return
      item = it
      seasons = list
      const cur = pickEpisode(list.flatMap((s) => s.episodes))
      courante = Math.max(0, list.findIndex((s) => s.episodes.some((e) => e.id === cur?.id)))
    })().catch((e) => { if (!gone) { failed = true; if (!(e instanceof ApiError && e.status === 404)) notify.error(e, 'Ce titre est indisponible') } })
    return () => { gone = true }
  })
</script>

{#if item}
  {@const title = item.title}
  <div class="film-page film-page--flush" use:garderPlace>
    <div class="film-hero">
      <span class="film-hero-art"><FilmPoster id={item.id} {title} image={item.backdrop} type="fond" width={1280} /></span>
      <a class="film-back plbls-button plbls-button--compact film-btn-clair" href={retour.href} data-retour><Icon name="gauche" size={14} /> {retour.label}</a>
      <div class="film-hero-body">
        {#if item.kind !== 'series' || item.poster}<span class="film-card-art film-body-poster"><FilmPoster id={item.id} {title} image={item.poster} width={480} /></span>{/if}
        <div class="film-info">
          <p class="v-eyebrow">{facts}</p>
          <h1>{title}</h1>
          {#if item.overview}<p class="film-overview">{item.overview}</p>{/if}
          {#if play || item.kind !== 'series' || tous.length}
            {@const verb = `${started ? 'Reprendre' : 'Regarder'} seul`}
            <div class="film-actions">
              {#if play}
                <a class="plbls-button film-btn-rose" href={hrefs.films('watch', play.id)} aria-label={item.kind === 'series' && play.season != null && play.episode != null ? `${verb}, saison ${play.season} épisode ${play.episode}` : undefined}><Icon name="lecture" size={18} /> {verb}{item.kind === 'series' && short(play) ? ` · ${short(play)}` : ''}</a>
                {#if cinema}<Bouton class="film-btn-clair" onclick={() => (picker = true)}><Icon name="film" size={18} /> Regarder au cinéma</Bouton>{/if}
                {#if telecharger && item.kind !== 'series'}<FilmDownload item={play} />{/if}
              {/if}
              {#if item.kind === 'series'}
                <Bouton class="film-btn-clair" onclick={() => void marquer(id, tous, !serieVue)}><Icon name="ok" size={18} /> Marquer la série comme {serieVue ? 'non vue' : 'vue'}</Bouton>
              {:else}
                <Bouton class="film-btn-clair" onclick={() => item && void marquer(id, [item], !item.progress?.seen)}><Icon name="ok" size={18} /> Marquer comme {item.progress?.seen ? 'non vu' : 'vu'}</Bouton>
              {/if}
              {#if prog}
                <span class="film-progress"><span class="v-mono">{remaining(prog)}</span><span class="film-bar"><span style="width:{percent(prog)}"></span></span></span>
              {:else if item.progress?.seen}
                <span class="v-tag ok film-seen"><Icon name="ok" size={14} /> Vu</span>
              {/if}
            </div>
          {/if}
          {#if item.available === false && item.kind !== 'series'}
            <p class="v-note film-absent"><Etiquette>Indisponible</Etiquette> Le fichier de ce titre n’est plus sur le serveur.{#if item.progress?.seen && item.seen_at} Il reste dans ton historique.{/if}</p>
          {/if}
          {#if item.audio?.length || item.subtitles?.length || item.image_subtitles}
            <dl class="film-tracks v-note">
              {#if item.audio?.length}<div><dt>Audio</dt><dd>{item.audio.map(trackName).join(' · ')}</dd></div>{/if}
              {#if item.subtitles?.length}<div><dt>Sous-titres</dt><dd>{item.subtitles.map(trackName).join(' · ')}</dd></div>{/if}
              {#if item.image_subtitles}<div><dt>Non lisibles</dt><dd>{imageSubtitles(item.image_subtitles)}</dd></div>{/if}
            </dl>
          {/if}
        </div>
      </div>
    </div>
    {#if seasons.length}
      <section class="film-body">
        <div class="film-eps-head">
          <h2 class="v-titre">Épisodes</h2>
          {#if seasons.length > 1}
            <Segments class="film-seasons" label="Saison" valeur={shown} onchange={(v) => router.regler({ saison: v })} options={seasons.map((s, i) => ({ valeur: i, label: s.season.title }))} />
          {/if}
          <span class="v-mono v-mute film-eps-vus">{vus} vu{vus > 1 ? 's' : ''} sur {episodes.length}</span>
          {#if episodes.length}<Bouton variante="contour" compact onclick={() => void marquer(seasons[shown].season.id, episodes, !saisonVue)}>Marquer la saison comme {saisonVue ? 'non vue' : 'vue'}</Bouton>{/if}
          {#if app.entracteMe?.permissions.request}<button class="film-lien film-eps-demande" onclick={demander}>Il manque une saison ? La demander</button>{/if}
        </div>
        <ol class="film-episodes">
          {#each episodes as e (e.id)}
            {@const cur = e.id === next?.id && !!e.progress && !e.progress.seen}
            <li class="film-episode-ligne" class:dl={telecharger && e.available !== false}>
              <a class="film-episode" class:cur class:off={e.available === false} href={e.available === false ? undefined : hrefs.films('watch', e.id)} aria-disabled={e.available === false || undefined}>
                <span class="film-episode-n v-mono">{e.episode ?? ''}</span>
                {#if e.poster}
                  <span class="film-episode-art"><FilmPoster id={e.id} title={e.title} image={e.poster} width={240} /><span class="film-episode-play" aria-hidden="true"><Icon name="lecture" size={16} /></span></span>
                {:else}
                  <span class="film-episode-play" aria-hidden="true"><Icon name="lecture" size={16} /></span>
                {/if}
                <span class="grow film-episode-body">
                  <strong class="v-ell">{e.title}</strong>
                  {#if e.available === false}<span class="v-note">Indisponible</span>
                  {:else if e.progress?.seen}<span class="v-note film-seen"><Icon name="ok" size={14} /> Vu</span>
                  {:else if e.progress}<span class="v-mono film-left">{remaining(e.progress)}</span><span class="film-bar"><span style="width:{percent(e.progress)}"></span></span>
                  {:else}<span class="v-note">Pas encore vu</span>{/if}
                </span>
                <span class="v-mono v-mute film-episode-duree">{shortDuration(e.duration)}</span>
              </a>
              <span class="film-episode-actions">
                {#if telecharger && e.available !== false}<FilmDownload item={e} compact />{/if}
                <BoutonIcone icone="ok" actif={!!e.progress?.seen} label="Vu : {short(e)}, {e.title}" titre={e.progress?.seen ? 'Marquer comme non vu' : 'Marquer comme vu'} onclick={() => void marquer(e.id, [e], !e.progress?.seen)} />
              </span>
            </li>
          {/each}
        </ol>
      </section>
    {/if}
  </div>
  {#if picker && play}
    <WatchPicker links={[`film:${play.id}`]} kind="cinema" position={resumeAt(play)} onclose={() => (picker = false)} />
  {/if}
{:else if failed}
  <div class="film-page"><div class="film-missing"><Icon name="alerte" /><span class="grow">Ce titre est indisponible.</span><a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.films()}>Retour à la bibliothèque</a></div></div>
{:else}
  <div class="film-page"><Loader /></div>
{/if}

<style>
  .film-episode.off { opacity: 0.55; cursor: default; }
  .film-episode-ligne { position: relative; }
  .film-episode-ligne > .film-episode { padding-right: 64px; }
  .film-episode-ligne.dl > .film-episode { padding-right: 112px; }
  .film-episode-actions { position: absolute; top: 50%; right: 12px; display: flex; align-items: center; gap: 4px; transform: translateY(-50%); }
  .film-episode-actions :global(.v-ib) { border-radius: 50%; }
  .film-episode-actions > :global(.film-dl-mini) { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 50%; color: var(--gris); }
  .film-episode-actions > :global(.film-dl-mini:hover) { background: color-mix(in srgb, var(--encre) 10%, transparent); color: var(--encre); }
  .film-episode-actions > :global(.film-dl-mini:focus-visible) { outline: none; box-shadow: var(--anneau); }
  .film-episode-ligne:has(.cur) :global(.film-dl-mini), .film-episode-ligne:has(.cur) :global(.v-ib) { color: var(--encre); }
  .film-absent { display: flex; align-items: center; gap: var(--espace-2); }
  @media (max-width: 720px) { .dl .film-episode-duree { display: none; } }
</style>
