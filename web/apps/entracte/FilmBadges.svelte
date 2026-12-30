<script lang="ts">
  import { Attente, Icon, EtatVide, Segments } from '@plbls/ui-svelte'
  import { filmsApi } from './api'
  import { Lecture } from '../../socle/lib/lecture.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import FilmBadgeCarte from './FilmBadgeCarte.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { afficheBadge, cleBadge, dateBadge, detailsBadge, etiquetteBadge, lireCleBadge, type FilmBadge, type GenreBadge } from './badges'

  let { cle }: { cle?: string } = $props()

  const FILTRES: { id: GenreBadge | ''; label: string }[] = [
    { id: '', label: 'Tous' },
    { id: 'movie', label: 'Films' },
    { id: 'season', label: 'Saisons' },
    { id: 'series', label: 'Séries' },
  ]
  const badges = new Lecture<FilmBadge[]>(async () => (await filmsApi.badges()).items, 'Impossible de lire tes badges pour le moment.')
  const items = $derived(badges.data ?? [])
  const filtre = $derived(router.parametre('genre') as GenreBadge | '')
  const ouvert = $derived(cle ? items.find((b) => cleBadge(b) === cle) : undefined)

  const visibles = $derived(filtre ? items.filter((b) => b.kind === filtre) : items)
  const compte = (id: GenreBadge | '') => (id ? items.filter((b) => b.kind === id).length : items.length)

  void badges.lire()

  $effect(() => {
    if (!cle || !badges.data || ouvert) return
    const ref = lireCleBadge(cle)
    router.remplacer(ref ? hrefFilms('item', ref.title_id) : hrefFilms('badges'))
  })

</script>

<div class="film-page" use:garderPlace>
  {#if items.length}
    <div class="film-filters">
      <Segments label="Type de badge" valeur={filtre} onchange={(v) => router.regler({ genre: v })} options={FILTRES.filter((f) => !f.id || compte(f.id)).map((f) => ({ valeur: f.id, label: f.label, compte: compte(f.id) }))} />
    </div>
  {/if}
  <details class="film-badges-regle">
    <summary>Comment gagner un badge ?</summary>
    <p class="v-note">Un badge se gagne en regardant vraiment : au moins 90 % de la durée lue. L’intro passée avec « Passer l’intro » et la fin passée avec « Épisode suivant » comptent ; avancer à la main, non. Une saison compte quand tous ses épisodes sont regardés, une série quand toutes ses saisons le sont.</p>
  </details>
  {#if !badges.data}
    <Attente erreur={badges.erreur} reessayer={badges.lire} texte="Lecture de tes badges…" />
  {:else if !items.length}
    <EtatVide icone="medaille">Aucun badge pour l’instant. Termine un film ou une saison pour gagner le premier.</EtatVide>
  {:else}
    <div class="film-grid">
      {#each visibles as b (cleBadge(b))}
        {@const a = afficheBadge(b)}
        <button type="button" class="film-card film-badge" onclick={() => router.go(hrefFilms('badge', cleBadge(b)))} aria-label={`${etiquetteBadge(b)} : ${b.title}. Ouvrir`}>
          <span class="film-card-art">
            <FilmPoster id={a.id} title={b.title} image={a.image} />
            <span class="film-badge-sceau" aria-hidden="true"><Icon name="ok" size={18} /></span>
          </span>
          <span class="film-badge-etiquette">{etiquetteBadge(b)}</span>
          <strong class="v-ell">{b.title}</strong>
          <span class="v-mono v-mute v-ell">{detailsBadge(b) || ' '}</span>
          <span class="v-note v-ell">le {dateBadge(b.obtained_at)}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

{#if ouvert}<FilmBadgeCarte badge={ouvert} onclose={() => router.remonter(hrefFilms('badges'))} />{/if}

<style>
  .film-badges-regle { max-width: 70ch; }
  .film-badges-regle summary { min-height: var(--cible); align-content: center; color: var(--gris); text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .film-badges-regle p { margin: var(--espace-2) 0 0; }
  .film-badge { border: 0; background: none; padding: 0; text-align: left; font: inherit; color: inherit; cursor: pointer; }
  .film-badge:focus-visible { outline: none; box-shadow: var(--anneau); border-radius: var(--r-l); }
  .film-badge-sceau { position: absolute; right: 8px; bottom: 8px; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; background: var(--rose-texte); color: var(--surface); box-shadow: var(--o1); }
  .film-badge-etiquette { font-size: 12px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; color: var(--rose-texte); }
</style>
