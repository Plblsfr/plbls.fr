<script lang="ts">
  import { Attente, EtatVide, Etiquette, Bouton, BoutonIcone, confirmer } from '@plbls/ui-svelte'
  import { filmsApi } from '../../lib/api'
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { garderPlace } from '../../lib/place.svelte'
  import FilmPoster from './FilmPoster.svelte'
  import { films } from './films.svelte'
  import { episodeLabel, episodesLabel, historyDays, shortDuration, type FilmItem, type HistoryEntry } from './films'

  let items = $state<FilmItem[]>([])
  let total = $state(0)
  let loading = $state(true)
  let erreur = $state('')
  let turn = 0

  const days = $derived(historyDays(items, new Date()))
  const serie = (e: HistoryEntry) => e.item.kind === 'episode' && !!e.item.series_id
  const groupe = (e: HistoryEntry) => e.episodes.length > 1
  const cible = (e: HistoryEntry) => hrefs.films('item', groupe(e) ? e.item.series_id! : e.item.id)
  const titre = (e: HistoryEntry) => e.item.series_title ?? e.item.title
  const heure = (e: HistoryEntry) => new Date(e.seen_at).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
  function detail(e: HistoryEntry): string {
    if (groupe(e)) return `${episodesLabel(e.episodes)} · ${e.episodes.length} épisodes`
    if (serie(e)) return [episodeLabel(e.item), e.item.title].filter(Boolean).join(' · ')
    return ['Film', e.item.year, e.item.duration ? shortDuration(e.item.duration) : ''].filter(Boolean).join(' · ')
  }

  async function load(start: number) {
    const mine = ++turn
    loading = true
    try {
      const r = await filmsApi.seen(start)
      if (mine !== turn) return
      items = start ? [...items, ...r.items.filter((i) => !items.some((d) => d.id === i.id))] : r.items
      total = r.total
      erreur = ''
    } catch (e) {
      if (mine !== turn) return
      if (start) notify.error(e, 'La suite de l’historique ne s’affiche pas')
      else erreur = messageOf(e, 'Impossible de lire ton historique pour le moment. Rien n’est effacé.')
    } finally { if (mine === turn) loading = false }
  }

  let page: HTMLElement
  async function retirer(e: HistoryEntry) {
    const quoi = groupe(e) ? `${titre(e)} · ${episodesLabel(e.episodes)}` : serie(e) ? `${titre(e)} · ${episodeLabel(e.item)}` : titre(e)
    if (!(await confirmer({ titre: 'Retirer de l’historique ?', message: `« ${quoi} » reste marqué comme vu. Tes badges et tes statistiques ne changent pas.`, action: 'Retirer' }))) return
    const ids = new Set(e.episodes.map((x) => x.id))
    const retires = items.filter((i) => ids.has(i.id))
    items = items.filter((i) => !ids.has(i.id))
    total -= retires.length
    page.focus({ preventScroll: true })
    try {
      await filmsApi.removeHistory([...ids])
      films.seen = total
      notify.ok('Retiré de l’historique.')
    } catch (err) {
      items = [...items.filter((i) => !ids.has(i.id)), ...retires].sort((a, b) => (b.seen_at ?? '').localeCompare(a.seen_at ?? ''))
      total += retires.length
      notify.error(err, 'L’historique n’a pas pu être modifié')
    }
  }

  $effect(() => { void load(0) })
  completerEntete(() => (total ? { detail: `${total} ${total > 1 ? 'titres vus' : 'titre vu'}` } : {}))
</script>

<div class="film-page" bind:this={page} tabindex="-1" use:garderPlace>
  {#if erreur || (loading && !items.length)}
    <Attente {erreur} reessayer={() => load(0)} texte="Lecture de ton historique…" />
  {:else if !days.length}
    <EtatVide icone="film" texte="Ce que tu as vu s’inscrit ici, jour par jour, quand tu l’as regardé jusqu’au bout.">
      {#snippet action()}<a class="plbls-button plbls-button--contour" href={hrefs.films()}>Voir les films</a>{/snippet}
    </EtatVide>
  {:else}
    {#each days as d (d.key)}
      <section class="film-jour" aria-label={d.label}>
        <h3 class="v-titre film-jour-titre">{d.label}</h3>
        <ul class="film-jour-liste">
          {#each d.entries as e (e.key)}
            <li class="film-vu-ligne">
              <a class="film-vu" href={cible(e)}>
                <span class="film-vu-art"><FilmPoster id={serie(e) ? e.item.series_id! : e.item.id} title={titre(e)} image={serie(e) || e.item.poster} /></span>
                <span class="film-vu-texte">
                  <strong>{titre(e)}</strong>
                  <span class="v-note v-ell">{detail(e)}</span>
                </span>
                {#if e.episodes.every((x) => x.available === false)}<Etiquette>Indisponible</Etiquette>{/if}
                <span class="v-mono v-mute film-vu-heure">{heure(e)}</span>
              </a>
              <BoutonIcone class="film-vu-retirer" icone="x" label="Retirer {titre(e)} de l’historique" titre="Retirer de l’historique" onclick={() => void retirer(e)} />
            </li>
          {/each}
        </ul>
      </section>
    {/each}
    {#if items.length < total}
      <Bouton variante="contour" class="film-more" disabled={loading} onclick={() => void load(items.length)}>Afficher plus</Bouton>
    {/if}
  {/if}
</div>

<style>
  .film-page:focus { outline: none; }
  .film-vu-ligne { position: relative; }
  .film-vu-ligne > .film-vu { padding-right: 60px; }
  .film-vu-ligne > :global(.film-vu-retirer) { position: absolute; top: 50%; right: 8px; transform: translateY(-50%); }
  .film-jour { display: flex; flex-direction: column; gap: 10px; }
  .film-jour-titre { font-size: 15px; color: var(--gris); }
  .film-jour-liste { display: flex; flex-direction: column; gap: 8px; margin: 0; padding: 0; list-style: none; }
  .film-vu { display: flex; align-items: center; gap: 14px; padding: 8px 18px 8px 8px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); color: inherit; text-decoration: none; transition: background var(--d) var(--sortie); }
  .film-vu:hover { background: var(--papier-2); }
  .film-vu:focus-visible { outline: none; box-shadow: var(--anneau); }
  .film-vu-art { position: relative; flex: none; width: 44px; aspect-ratio: 2 / 3; overflow: hidden; border-radius: var(--r-xs); }
  .film-vu-art :global(.film-art-title) { display: none; }
  .film-vu-art :global(.film-art--flat) { padding: 0; }
  .film-vu-texte { display: flex; flex-direction: column; flex: 1; min-width: 0; gap: 2px; }
  .film-vu-texte strong { font-size: 14.5px; overflow-wrap: anywhere; }
  .film-vu-heure { flex: none; }
</style>
