<script lang="ts">
  import { Attente, Icon, EtatVide, Bouton, BoutonIcone, Segments, Squelette } from '@plbls/ui-svelte'
  import { filmsApi } from '../../lib/api'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { garderPlace } from '../../lib/place.svelte'
  import FilmApercu from './FilmApercu.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import { films } from './films.svelte'
  import { episodeLabel, percent, remaining, shortDuration, yearOptions, type FilmItem } from './films'

  let { section }: { section?: string } = $props()

  const PAGE = 40
  const ACCUEIL = 14
  const YEARS = yearOptions(new Date().getFullYear())
  const TYPES = [{ valeur: '', label: 'Tout' }, { valeur: 'movie', label: 'Films' }, { valeur: 'series', label: 'Séries' }]
  const catalogue = $derived(section === 'catalogue')
  const nature = $derived(section === 'movies' ? 'movie' : section === 'series' ? 'series' : catalogue ? router.parametre('type') : '')
  const genre = $derived(router.parametre('genre'))
  const year = $derived(router.parametre('annee'))
  const sort = $derived(router.parametre('tri') || 'recent')
  let genres = $state<string[]>([])
  let items = $state<FilmItem[]>([])
  let total = $state(0)
  let loading = $state(true)
  let erreur = $state('')
  let apercu = $state<FilmItem | null>(null)
  let turn = 0

  const fromList = $derived(section === 'continue')
  const accueil = $derived(!section)
  const affiches = $derived(fromList ? films.resume : items)
  const filtering = $derived(!!(genre || year || (catalogue && nature)))
  const gridHeading = $derived(accueil ? (filtering ? genre || 'Résultats' : 'Ajouts récents') : '')
  const showResume = $derived(accueil && !filtering && films.resume.length > 0)
  const une = $derived(films.resume[0])
  const suite = $derived(films.resume.slice(1, 4))
  const meta = (i: FilmItem) => i.kind === 'series' ? 'Série' : [i.year, i.duration ? shortDuration(i.duration) : ''].filter(Boolean).join(' · ')
  const target = (i: FilmItem) => hrefs.films('item', i.id)
  const fromSeries = (i: FilmItem) => i.kind === 'episode' && !!i.series_id
  const fiche = (i: FilmItem) => hrefs.films('item', fromSeries(i) ? i.series_id! : i.id)
  const sur = (i: FilmItem) => (i.kind === 'episode' ? ['Série', episodeLabel(i)].filter(Boolean).join(' · ') : 'Film')
  const reste = (i: FilmItem) => [i.series_title ? i.title : '', i.progress ? remaining(i.progress) : ''].filter(Boolean).join(' · ')

  function params(start: number): Record<string, string> {
    const p: Record<string, string> = { start: String(start), limit: String(accueil && !filtering ? ACCUEIL : PAGE), sort }
    if (nature) p.kind = nature
    if (genre) p.genre = genre
    if (year) p.year = year
    return p
  }

  async function load(start: number) {
    const mine = ++turn
    const cle = [section, nature, genre, year, sort].join('|')
    const garde = start ? undefined : films.listes.get(cle)
    if (garde) ({ items, total } = garde)
    loading = true
    try {
      if (fromList) {
        await films.relireReprise()
      } else {
        let lus = start ? items : []
        do {
          const r = await filmsApi.library(params(lus.length))
          if (mine !== turn) return
          lus = [...lus, ...r.items]
          total = r.total
          if (!r.items.length) break
        } while (garde && lus.length < Math.min(garde.items.length, total))
        items = lus
        films.listes.set(cle, { items, total })
      }
      if (mine === turn) erreur = ''
    } catch (e) {
      if (mine !== turn) return
      if (start) notify.error(e, 'La suite de la liste ne s’affiche pas')
      else erreur = messageOf(e, 'Entracte ne répond pas. Tes films et ta place dans chacun sont gardés.')
    } finally { if (mine === turn) loading = false }
  }

  function ouvrirApercu(e: MouseEvent, i: FilmItem) {
    if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return
    e.preventDefault()
    apercu = i
  }

  let page: HTMLElement
  async function retirer(i: FilmItem) {
    const titre = i.series_title ?? i.title
    page.focus({ preventScroll: true })
    try {
      await films.retirerReprise(i)
      const p = i.progress
      if (p?.position) notify.annulable(`« ${titre} » n’est plus dans Reprendre.`, async () => { await filmsApi.progress(i.id, p.position, p.duration); await films.relireReprise() })
      else notify.ok(`« ${titre} » n’est plus dans Reprendre.`, { label: 'Ouvrir', run: () => router.go(fiche(i)) })
    } catch (e) { notify.error(e, `« ${titre} » n’a pas pu être retiré de Reprendre`) }
  }

  $effect(() => { section; nature; genre; year; sort; erreur = ''; void load(0) })
  const lireGenres = () => filmsApi.genres().then((g) => { genres = g.genres }).catch(() => {})
  const relire = () => Promise.all([load(0), genres.length ? null : lireGenres(), accueil ? films.refresh(!!app.entracteMe?.permissions.admin).catch(() => {}) : null])
  void lireGenres()
</script>

<div class="film-page" bind:this={page} tabindex="-1" use:garderPlace>
  {#if !accueil && !fromList}
    <div class="film-filters">
        {#if catalogue}<Segments label="Films ou séries" valeur={nature} onchange={(v) => router.regler({ type: v })} options={TYPES} />{/if}
        <label class="film-filter"><span class="v-sr">Genre</span>
          <select class="plbls-select film-select" bind:value={() => genre, (v) => router.regler({ genre: v })}><option value="">Genre</option>{#each genres as g (g)}<option value={g}>{g}</option>{/each}</select>
        </label>
        <label class="film-filter"><span class="v-sr">Année</span>
          <select class="plbls-select film-select" bind:value={() => year, (v) => router.regler({ annee: v })}>{#each YEARS as y (y.value)}<option value={y.value}>{y.value ? y.label : 'Année'}</option>{/each}</select>
        </label>
        <label class="film-filter"><span class="v-sr">Tri</span>
          <select class="plbls-select film-select" bind:value={() => sort, (v) => router.regler({ tri: v === 'recent' ? '' : v })}><option value="recent">Ajout récent</option><option value="title">Titre</option><option value="year">Année</option></select>
        </label>
    </div>
  {/if}

  {#if showResume && une}
    <section class="film-section">
      <div class="film-section-head"><h2 class="v-titre"><span class="film-surligne">Reprendre</span></h2>{#if films.resume.length > 1}<a class="v-note film-all" href={hrefs.films('continue')}>Tout voir · {films.resume.length}</a>{/if}</div>
      <div class="film-une">
        <article class="film-une-grand">
          <span class="film-une-art"><FilmPoster id={une.id} title={une.series_title ?? une.title} image={une.backdrop} type="fond" width={1280} /></span>
          <p class="film-une-sur">{sur(une)}</p>
          <div class="film-une-bas">
            <h3>{une.series_title ?? une.title}</h3>
            {#if reste(une)}<p class="film-une-reste">{reste(une)}</p>{/if}
            {#if une.progress}<span class="film-bar"><span style="width:{percent(une.progress)}"></span></span>{/if}
            <div class="film-une-actions">
              <a class="plbls-button film-btn-rose" href={hrefs.films('watch', une.id)}><Icon name="lecture" size={18} /> Reprendre</a>
              <a class="plbls-button film-btn-clair" href={fiche(une)}>Voir la fiche</a>
              <Bouton class="film-btn-clair" onclick={() => void retirer(une)}>Retirer de Reprendre</Bouton>
            </div>
          </div>
        </article>
        {#if suite.length}
          <div class="film-une-suite">
            {#each suite as r (r.id)}
              <div class="film-retirable">
                <a class="film-reprise" href={hrefs.films('watch', r.id)}>
                  <span class="film-reprise-art"><FilmPoster id={r.id} title={r.series_title ?? r.title} image={r.backdrop} type="fond" width={480} /><span class="film-reprise-play" aria-hidden="true"><Icon name="lecture" size={14} /></span></span>
                  <span class="film-reprise-meta">
                    <strong>{r.series_title ?? r.title}</strong>
                    {#if episodeLabel(r) || r.progress}<span class="v-mono v-mute">{[episodeLabel(r), r.progress ? remaining(r.progress) : ''].filter(Boolean).join(' · ')}</span>{/if}
                    <span class="film-bar"><span style="width:{percent(r.progress)}"></span></span>
                  </span>
                </a>
                <BoutonIcone class="film-retirer" icone="x" label="Retirer {r.series_title ?? r.title} de Reprendre" titre="Retirer de Reprendre" onclick={() => void retirer(r)} />
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </section>
  {/if}

  <section class="film-section">
    {#if gridHeading}
      <div class="film-section-head"><h2 class="v-titre">{gridHeading}</h2>
        {#if filtering}<Bouton variante="contour" compact onclick={() => router.regler({ genre: '', annee: '' })}>Effacer le filtre</Bouton>
        {:else}<a class="v-note film-all" href={hrefs.films('movies')}>Tous les films</a><a class="v-note film-all" href={hrefs.films('series')}>Toutes les séries</a>{/if}
      </div>
    {/if}
    {#if erreur || (loading && !affiches.length)}
      <Attente {erreur} reessayer={relire}>
        <div class="film-grid film-attente" role="status" aria-label="Lecture des titres">
          {#each { length: 12 }, i (i)}<span class="film-card" aria-hidden="true"><span class="film-card-art"><Squelette forme="bloc" /></span><Squelette nombre={2} /></span>{/each}
        </div>
      </Attente>
    {:else if !affiches.length}
      <EtatVide icone="film" texte={fromList ? 'Les films que tu commences t’attendent ici, à l’endroit où tu t’es arrêté.' : filtering ? 'Aucun titre ne correspond.' : 'Aucun titre disponible pour l’instant.'}>
        {#snippet action()}{#if fromList}<a class="plbls-button plbls-button--contour" href={hrefs.films()}>Voir les films</a>{:else if filtering}<Bouton variante="contour" onclick={() => router.regler({ type: '', genre: '', annee: '' })}>Effacer les filtres</Bouton>{/if}{/snippet}
      </EtatVide>
    {:else}
      <div class="film-grid">
        {#each affiches as i (i.id)}
          <div class="film-retirable">
            <a class="film-card" href={target(i)} aria-haspopup={catalogue ? 'dialog' : undefined} onclick={catalogue ? (e) => ouvrirApercu(e, i) : undefined}>
              <span class="film-card-art">
                <FilmPoster id={fromSeries(i) ? i.series_id! : i.id} title={i.series_title ?? i.title} image={fromSeries(i) || i.poster} />
                {#if i.available === false}<span class="film-card-vu film-card-absent">Indisponible</span>
                {:else if i.progress?.seen}<span class="film-card-vu"><Icon name="ok" size={14} /> Vu</span>{/if}
              </span>
              <strong class="v-ell">{i.series_title ?? i.title}</strong>
              <span class="v-mono v-mute v-ell">{episodeLabel(i) || meta(i)}</span>
              {#if i.progress && !i.progress.seen}<span class="v-mono film-left">{remaining(i.progress)}</span><span class="film-bar"><span style="width:{percent(i.progress)}"></span></span>{/if}
            </a>
            {#if fromList}<BoutonIcone class="film-retirer" icone="x" label="Retirer {i.series_title ?? i.title} de Reprendre" titre="Retirer de Reprendre" onclick={() => void retirer(i)} />{/if}
          </div>
        {/each}
      </div>
      {#if !fromList && (!accueil || filtering) && items.length < total}
        <Bouton variante="contour" class="film-more" disabled={loading} onclick={() => void load(items.length)}>Afficher plus</Bouton>
      {/if}
    {/if}
  </section>

  {#if accueil && !filtering && genres.length}
    <section class="film-section">
      <h2 class="v-titre">Parcourir par genre</h2>
      <div class="film-genres">
        {#each genres as g (g)}<button class="film-genre" onclick={() => router.regler({ genre: g })}>{g}</button>{/each}
      </div>
    </section>
  {/if}
</div>
{#if apercu}<FilmApercu item={apercu} onclose={() => (apercu = null)} />{/if}

<style>
  .film-page:focus { outline: none; }
  .film-retirable { position: relative; min-width: 0; }
  .film-retirable > .film-reprise { padding-right: 64px; }
  .film-retirable > .film-reprise ~ :global(.film-retirer) { position: absolute; top: 50%; right: 10px; transform: translateY(-50%); }
  .film-retirable:has(> .film-card) { container-type: inline-size; }
  .film-retirable > .film-card:not(:only-child) > .v-ell { padding-right: max(36px, var(--cible)); }
  .film-retirable > .film-card ~ :global(.film-retirer) { position: absolute; top: calc(150cqi + 4px); right: 0; }
  @media (max-width: 720px) { .film-grid:has(:global(.film-retirer)) { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .film-card-absent { background: var(--papier); color: var(--encre-douce, inherit); }
</style>
