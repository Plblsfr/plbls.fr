<script lang="ts">
  import { Attente, EtatVide, Icon, Etiquette, confirmer, Segments, Bouton, BoutonIcone, menuFrom } from '@plbls/ui-svelte'
  import { ApiError } from '../../socle/http'
  import { filmsApi } from './api'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { entracte } from './entracte.svelte'
  import { messageOf, notify } from '../../socle/lib/ui'
  import { messagerie } from '../../socle/messagerie'
  import FilmPoster from './FilmPoster.svelte'
  import FilmDownload from './FilmDownload.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { hrefRecherche } from './entracte'
  import { films } from './films.svelte'
  import { episodeLabel, imageSubtitles, markedProgress, percent, pickEpisode, remaining, resumeAt, shortDuration, spokenTracks, type FilmDetail, type FilmItem } from './films'

  let { id }: { id: string } = $props()

  let item = $state<FilmDetail | null>(null)
  let seasons = $state<{ season: FilmItem; episodes: FilmItem[] }[]>([])
  const saison = $derived(router.parametre('saison'))
  let courante = $state(0)
  const shown = $derived(saison && Number(saison) < seasons.length ? Number(saison) : courante)
  let picker = $state(false)
  let absent = $state(false)
  let erreur = $state('')

  const episodes = $derived(seasons[shown]?.episodes ?? [])
  const tous = $derived(seasons.flatMap((s) => s.episodes))
  const next = $derived(pickEpisode(tous, films.resume))
  const play = $derived(item?.kind === 'series' ? next : item && item.available !== false ? item : undefined)
  const cinema = messagerie()?.cinema
  const seance = $derived(cinema?.ouvert() ? cinema.seance([...(play ? [play.id] : []), ...tous.map((e) => e.id)]) : undefined)
  const telecharger = $derived(!!entracte.moi?.permissions.download)
  const started = $derived(!!play && resumeAt(play) > 0)
  const prog = $derived(play?.progress && !play.progress.seen ? play.progress : null)
  const dl: Record<string, FilmDownload | undefined> = {}
  const menuEpisode = (el: HTMLElement, e: FilmItem) => menuFrom(el, [
    ...(telecharger && e.available !== false ? [{ label: 'Télécharger', run: () => dl[e.id]?.ouvrir() }] : []),
    { label: e.progress?.seen ? 'Marquer comme non vu' : 'Marquer comme vu', run: () => void marquer(e.id, [e], !e.progress?.seen, `« ${e.title} »`) },
  ])
  const vus = $derived(episodes.filter((e) => e.progress?.seen).length)
  const retour = $derived(item?.kind === 'series' ? { href: hrefFilms('series'), label: 'Séries', vers: hrefFilms('catalogue') } : item?.kind === 'movie' ? { href: hrefFilms('movies'), label: 'Films', vers: hrefFilms('catalogue') } : { href: hrefFilms(), label: 'Bibliothèque' })
  completerEntete(() => (item ? { titre: item.title, retour } : { retour }))
  const serieVue = $derived(tous.length > 0 && tous.every((e) => e.progress?.seen))
  const saisonVue = $derived(episodes.length > 0 && vus === episodes.length)
  let envoi = false
  async function marquer(cible: string, titres: FilmItem[], vu: boolean, quoi: string) {
    if (envoi) return
    const changes = titres.filter((t) => !!t.progress?.seen !== vu)
    const commence = titres.length > 1 ? titres.find((t) => resumeAt(t) > 0) : undefined
    if (commence || changes.length > 3) {
      const place = commence ? `Ta place dans ${commence.episode != null ? `l’épisode ${commence.episode}` : `« ${commence.title} »`} sera oubliée.` : 'Tu pourras annuler juste après.'
      const n = `${changes.length} épisode${changes.length > 1 ? 's' : ''}`
      if (!(await confirmer({ titre: vu ? `Marquer ${n} comme vu${changes.length > 1 ? 's' : ''} ?` : `Marquer ${n} comme non vu${changes.length > 1 ? 's' : ''} ?`, message: place, action: vu ? 'Marquer comme vu' : 'Marquer comme non vu' }))) return
    }
    envoi = true
    const avant = titres.map((t) => t.progress)
    for (const t of titres) t.progress = markedProgress(t, vu)
    try {
      await filmsApi.markSeen(cible, vu)
      void films.relire().catch(() => {})
      notify.annulable(`${vu ? 'Marqué comme vu' : 'Marqué comme non vu'} : ${quoi}.`, async () => {
        if (changes.length === titres.length) await filmsApi.markSeen(cible, !vu)
        else for (const t of changes) await filmsApi.markSeen(t.id, !vu)
        for (const [i, t] of titres.entries()) {
          const p = avant[i]
          if (p && !p.seen && p.position > 0) await filmsApi.progress(t.id, p.position, p.duration)
          t.progress = p
        }
        void films.relire().catch(() => {})
      })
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

  let tour = 0
  async function lire() {
    const wanted = id
    const mien = ++tour
    try {
      const it = await filmsApi.item(wanted)
      const list = it.kind === 'series'
        ? await Promise.all((await filmsApi.seasons(wanted)).items.map(async (season) => ({ season, episodes: (await filmsApi.episodes(season.id)).items })))
        : []
      if (mien !== tour) return
      item = it
      seasons = list
      const cur = pickEpisode(list.flatMap((s) => s.episodes))
      courante = Math.max(0, list.findIndex((s) => s.episodes.some((e) => e.id === cur?.id)))
    } catch (e) {
      if (mien !== tour) return
      if (e instanceof ApiError && e.status === 404) absent = true
      else erreur = messageOf(e, 'Entracte ne répond pas. Ta place dans ce titre est gardée.')
    }
  }

  $effect(() => {
    void id
    item = null
    seasons = []
    absent = false
    erreur = ''
    void lire()
    return () => { tour++ }
  })
</script>

{#if item}
  {@const title = item.title}
  <div class="film-page film-page--flush" use:garderPlace>
    <div class="film-hero">
      <span class="film-hero-art"><FilmPoster id={item.id} {title} image={item.backdrop} type="fond" width={1280} /></span>
      <div class="film-hero-body">
        {#if item.kind !== 'series' || item.poster}<span class="film-card-art film-body-poster"><FilmPoster id={item.id} {title} image={item.poster} width={480} /></span>{/if}
        <div class="film-info">
          <p class="v-eyebrow">{facts}</p>
          <h2>{title}</h2>
          {#if item.overview}<p class="film-overview">{item.overview}</p>{/if}
          {#if play || item.kind !== 'series' || tous.length}
            {@const verb = `${started ? 'Reprendre' : 'Regarder'} seul`}
            <div class="film-actions">
              {#if play}
                <a class="plbls-button film-btn-rose" href={hrefFilms('watch', play.id)} aria-label={item.kind === 'series' && play.season != null && play.episode != null ? `${verb}, saison ${play.season} épisode ${play.episode}` : undefined}><Icon name="lecture" size={18} /> {verb}{item.kind === 'series' && episodeLabel(play) ? ` · ${episodeLabel(play)}` : ''}</a>
                {#if seance}<Bouton class="film-btn-clair" onclick={() => (picker = true)}><Icon name="film" size={18} /> {seance.libelle}</Bouton>{/if}
                {#if telecharger && item.kind !== 'series'}<FilmDownload item={play} />{/if}
              {/if}
              {#if item.kind === 'series'}
                <Bouton class="film-btn-clair" onclick={() => void marquer(id, tous, !serieVue, `« ${title} »`)}><Icon name="ok" size={18} /> Marquer la série comme {serieVue ? 'non vue' : 'vue'}</Bouton>
              {:else}
                <Bouton class="film-btn-clair" onclick={() => item && void marquer(id, [item], !item.progress?.seen, `« ${title} »`)}><Icon name="ok" size={18} /> Marquer comme {item.progress?.seen ? 'non vu' : 'vu'}</Bouton>
              {/if}
              {#if prog}
                <span class="film-progress"><span class="v-mono">{remaining(prog)}</span><span class="film-bar"><span style="width:{percent(prog)}"></span></span></span>
              {:else if item.progress?.seen}
                <span class="v-tag ok film-seen"><Icon name="ok" size={14} /> Vu</span>
              {/if}
            </div>
          {/if}
          {#if item.available === false && item.kind !== 'series'}
            <p class="v-note film-absent"><Etiquette>Indisponible</Etiquette> Ce titre n’est plus disponible.{#if item.progress?.seen && item.seen_at} Il reste dans ton historique.{/if}</p>
          {/if}
          {#if item.audio?.length || item.subtitles?.length || item.image_subtitles}
            <dl class="film-tracks v-note">
              {#if item.audio?.length}<div><dt>Audio</dt><dd>{spokenTracks(item.audio)}</dd></div>{/if}
              {#if item.subtitles?.length}<div><dt>Sous-titres</dt><dd>{spokenTracks(item.subtitles)}</dd></div>{/if}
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
          {#if episodes.length}<Bouton variante="contour" compact onclick={() => void marquer(seasons[shown].season.id, episodes, !saisonVue, `« ${seasons[shown].season.title} »`)}>Marquer la saison comme {saisonVue ? 'non vue' : 'vue'}</Bouton>{/if}
          {#if entracte.moi?.permissions.request}<button class="film-lien film-eps-demande" onclick={demander}>Il manque une saison ? La demander</button>{/if}
        </div>
        <ol class="film-episodes">
          {#each episodes as e (e.id)}
            {@const cur = e.id === next?.id && !!e.progress && !e.progress.seen}
            <li class="film-episode-ligne" class:dl={telecharger && e.available !== false}>
              <a class="film-episode" class:cur class:off={e.available === false} href={e.available === false ? undefined : hrefFilms('watch', e.id)} aria-disabled={e.available === false || undefined}>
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
                {#if telecharger && e.available !== false}<FilmDownload item={e} compact bind:this={dl[e.id]} />{/if}
                <BoutonIcone class="film-episode-vu" icone="ok" actif={!!e.progress?.seen} label="Vu : {episodeLabel(e)}, {e.title}" titre={e.progress?.seen ? 'Marquer comme non vu' : 'Marquer comme vu'} onclick={() => void marquer(e.id, [e], !e.progress?.seen, `« ${e.title} »`)} />
                <BoutonIcone class="film-episode-plus" icone="more" label="Actions de {episodeLabel(e)}, {e.title}" titre="Actions" onclick={(ev) => menuEpisode(ev.currentTarget as HTMLElement, e)} />
              </span>
            </li>
          {/each}
        </ol>
      </section>
    {/if}
  </div>
  {#if picker && play && cinema && seance}
    <cinema.Fenetre links={[`film:${seance.film}`]} kind="cinema" position={resumeAt(play)} onclose={() => (picker = false)} />
  {/if}
{:else if absent}
  <div class="film-page"><EtatVide icone="film" titre="Ce titre n’est plus là" texte="Il n’est plus disponible, ou le lien est incomplet.">{#snippet action()}<a class="plbls-button" href={hrefFilms()}>Retour à la bibliothèque</a>{/snippet}</EtatVide></div>
{:else}
  <div class="film-page"><Attente titre="Ce titre ne s’affiche pas" {erreur} reessayer={lire} /></div>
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
  .film-episode-actions > :global(.film-episode-plus) { display: none; }
  @media (max-width: 480px) {
    .film-episode-ligne > .film-episode, .film-episode-ligne.dl > .film-episode { gap: 8px; padding-right: 52px; }
    .film-episode-actions { right: 4px; }
    .film-episode-actions > :global(.film-dl-mini), .film-episode-actions > :global(.film-episode-vu) { display: none; }
    .film-episode-actions > :global(.film-episode-plus) { display: grid; width: 44px; height: 44px; }
    .film-episode-n { width: 18px; }
    .film-episode-art { width: 72px; }
    .film-episode-duree { display: none; }
    .film-episode-body strong { overflow: visible; white-space: normal; overflow-wrap: anywhere; }
  }
</style>
