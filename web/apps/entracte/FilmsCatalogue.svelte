<script lang="ts">
  import { Attente, Bouton, EtatVide, Icon, Segments, Squelette } from '@plbls/ui-svelte'
  import { entracteApi, filmsApi } from './api'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { messageOf, notify } from '../../socle/lib/ui'
  import EntractePoster from './EntractePoster.svelte'
  import FilmApercu from './FilmApercu.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import { cleCatalogue, demandeEnCours, sansDoublons, TMDB_COURT, type CatalogueItem, type EntracteRequest } from './entracte'
  import { films } from './films.svelte'
  import { yearOptions } from './films'

  const PAGE = 40
  const FRAICHEUR_MS = 5 * 60_000
  const YEARS = yearOptions(new Date().getFullYear())
  const TYPES = [{ valeur: '', label: 'Tout' }, { valeur: 'movie', label: 'Films' }, { valeur: 'series', label: 'Séries' }]
  const TRIS_TOUS = [{ v: '', label: 'Les plus populaires' }, { v: 'rating', label: 'Les mieux notés' }, { v: 'recent', label: 'Sorties récentes' }]
  const TRIS_PRESENTS = [{ v: '', label: 'Ajout récent' }, { v: 'title', label: 'Titre' }, { v: 'year', label: 'Année' }]

  const type = $derived(router.parametre('type'))
  const genre = $derived(router.parametre('genre'))
  const annee = $derived(router.parametre('annee'))
  const tri = $derived(router.parametre('tri'))
  const presents = $derived(router.parametre('voir') === 'disponibles')
  const filtre = $derived(!!(type || genre || annee))
  const cle = $derived([type, genre, annee, tri, presents].join('|'))

  let genres = $state<string[]>([])
  let items = $state<CatalogueItem[]>([])
  let page = 0
  let encore = $state(false)
  let chargement = $state(true)
  let erreur = $state('')
  let ouvert = $state('')
  let tour = 0
  const choix = $derived(genre && !genres.includes(genre) ? [genre, ...genres] : genres)
  const apercu = $derived(items.find((i) => cleCatalogue(i) === ouvert))

  async function lire(n: number) {
    const f = { ...(type && { kind: type }), ...(genre && { genre }), ...(annee && { year: annee }), ...(tri && { sort: tri }) }
    if (!presents) return entracteApi.discover({ ...f, page: String(n) })
    const debut = (n - 1) * PAGE
    const [r, g] = await Promise.all([filmsApi.library({ ...f, start: String(debut), limit: String(PAGE) }), filmsApi.genres()])
    return { items: r.items.map((i): CatalogueItem => ({ ...i, present: true })), more: debut + r.items.length < r.total, genres: g.genres }
  }

  async function charger(n: number) {
    const mien = ++tour
    const ici = cle
    chargement = true
    erreur = ''
    try {
      const r = await lire(n)
      if (mien !== tour) return
      items = sansDoublons(n === 1 ? r.items : [...items, ...r.items])
      page = n
      encore = r.more
      genres = r.genres
      films.catalogues.set(ici, { items, page, encore, genres, le: Date.now() })
    } catch (e) {
      if (mien !== tour) return
      if (n > 1) notify.error(e, 'La suite du catalogue ne s’affiche pas')
      else erreur = messageOf(e, 'Le catalogue ne répond pas pour l’instant.')
    } finally { if (mien === tour) chargement = false }
  }

  $effect(() => {
    const garde = films.catalogues.get(cle)
    if (garde && Date.now() - garde.le < FRAICHEUR_MS) {
      tour++
      ;({ items, page, encore, genres } = garde)
      chargement = false
      erreur = ''
      return
    }
    items = []
    void charger(1)
  })

  const meta = (i: CatalogueItem) => [i.kind === 'series' ? 'Série' : 'Film', i.year].filter(Boolean).join(' · ')
  function ouvrir(e: MouseEvent, i: CatalogueItem) {
    if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return
    e.preventDefault()
    ouvert = cleCatalogue(i)
  }
  function demande(i: CatalogueItem, r: EntracteRequest) { i.request = r }
</script>

{#snippet carte(i: CatalogueItem)}
  <span class="film-card-art">
    {#if i.present && i.id}<FilmPoster id={i.id} title={i.title} image={!!i.poster} />
    {:else}<EntractePoster url={i.poster_url} title={i.title} seed={cleCatalogue(i)} />{/if}
    {#if i.progress?.seen}<span class="film-card-vu"><Icon name="ok" size={14} /> Vu</span>
    {:else if i.present && !presents}<span class="film-card-vu">Disponible</span>
    {:else if demandeEnCours(i)}<span class="film-card-vu cata-demande">Demandé</span>{/if}
  </span>
  <strong class="v-ell">{i.title}</strong>
  <span class="v-mono v-mute v-ell">{meta(i)}</span>
{/snippet}

<div class="film-page" use:garderPlace>
  <div class="film-filters">
    <Segments label="Films ou séries" valeur={type} onchange={(v) => router.regler({ type: v })} options={TYPES} />
    <label class="film-filter"><span class="v-sr">Genre</span>
      <select class="plbls-select film-select" bind:value={() => genre, (v) => router.regler({ genre: v })}><option value="">Genre</option>{#each choix as g (g)}<option value={g}>{g}</option>{/each}</select>
    </label>
    <label class="film-filter"><span class="v-sr">Année</span>
      <select class="plbls-select film-select" bind:value={() => annee, (v) => router.regler({ annee: v })}>{#each YEARS as y (y.value)}<option value={y.value}>{y.value ? y.label : 'Année'}</option>{/each}</select>
    </label>
    <label class="film-filter"><span class="v-sr">Disponibilité</span>
      <select class="plbls-select film-select" bind:value={() => (presents ? 'disponibles' : ''), (v) => router.regler({ voir: v, tri: '' })}><option value="">Tous les titres</option><option value="disponibles">Disponibles</option></select>
    </label>
    <label class="film-filter"><span class="v-sr">Tri</span>
      <select class="plbls-select film-select" bind:value={() => tri, (v) => router.regler({ tri: v })}>{#each presents ? TRIS_PRESENTS : TRIS_TOUS as t (t.v)}<option value={t.v}>{t.label}</option>{/each}</select>
    </label>
  </div>

  {#if erreur || (chargement && !items.length)}
    <Attente {erreur} reessayer={() => charger(1)}>
      <div class="film-grid film-attente" role="status" aria-label="Lecture du catalogue">
        {#each { length: 12 }, i (i)}<span class="film-card" aria-hidden="true"><span class="film-card-art"><Squelette forme="bloc" /></span><Squelette nombre={2} /></span>{/each}
      </div>
    </Attente>
  {:else if !items.length}
    <EtatVide icone="film" texte={filtre ? 'Aucun titre ne correspond.' : 'Aucun titre disponible pour l’instant.'}>
      {#snippet action()}{#if filtre}<Bouton variante="contour" onclick={() => router.regler({ type: '', genre: '', annee: '' })}>Effacer les filtres</Bouton>{/if}{/snippet}
    </EtatVide>
  {:else}
    <div class="film-grid">
      {#each items as i (cleCatalogue(i))}
        {#if i.present && i.id}<a class="film-card" href={hrefFilms('item', i.id)} aria-haspopup="dialog" onclick={(e) => ouvrir(e, i)}>{@render carte(i)}</a>
        {:else}<button type="button" class="film-card cata-bouton" aria-haspopup="dialog" onclick={(e) => ouvrir(e, i)}>{@render carte(i)}</button>{/if}
      {/each}
    </div>
    {#if encore}<Bouton variante="contour" class="film-more" disabled={chargement} onclick={() => void charger(page + 1)}>Afficher plus</Bouton>{/if}
  {/if}
  <p class="v-note cata-source">{TMDB_COURT}</p>
</div>
{#if apercu}<FilmApercu item={apercu} onclose={() => (ouvert = '')} ondemande={(r) => demande(apercu, r)} />{/if}

<style>
  .cata-bouton { padding: 0; border: 0; background: none; font: inherit; text-align: left; cursor: pointer; }
  .cata-demande { background: var(--papier); color: var(--encre); }
  .cata-source { margin: 0; }
  .film-filters > .film-filter:last-child { grid-column: auto; }
</style>
