<script lang="ts">
  import { Attente, Icon, EtatVide, Bouton } from '@plbls/ui-svelte'
  import FilmPoster from './FilmPoster.svelte'
  import EntractePoster from './EntractePoster.svelte'
  import EntracteRequests from './EntracteRequests.svelte'
  import RequestForm from './RequestForm.svelte'
  import { entracteApi } from './api'
  import { entracte } from './entracte.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { messageOf } from '../../socle/lib/ui'
  import { films } from './films.svelte'
  import { fermableParRetour } from '../../socle/lib/retour'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { splitSearch, stateLabel, stateTone, TMDB_COURT, type SearchResult } from './entracte'

  let items = $state<SearchResult[]>([])
  let tmdbError = $state(false)
  let loading = $state(false)
  let erreur = $state('')
  let asked = $state('')
  let turn = 0
  let version = $state(0)
  let miennes = $state<string[]>([])

  const canRequest = $derived(!!entracte.moi?.permissions.request)
  const groups = $derived(splitSearch(items))
  const text = $derived(router.parametre('q').trim())

  $effect(() => {
    const wanted = text
    void version
    turn++
    erreur = ''
    if (!wanted) { items = []; loading = false; return }
    loading = true
    const t = setTimeout(() => void chercher(), 300)
    return () => clearTimeout(t)
  })

  async function chercher() {
    const mine = ++turn
    loading = true
    try {
      const r = await entracteApi.search(text)
      if (mine !== turn) return
      items = r.items
      tmdbError = r.tmdb_error
      erreur = ''
    } catch (e) {
      if (mine === turn) { items = []; erreur = messageOf(e, 'La recherche ne répond pas.') }
    } finally { if (mine === turn) loading = false }
  }

  const key = (i: SearchResult) => `${i.kind}-${i.tmdb_id}`
  const meta = (i: SearchResult) => [i.kind === 'series' ? 'Série' : 'Film', i.year].filter(Boolean).join(' · ')
  const pending = (i: SearchResult) => !!i.request && (i.request.state === 'en_attente' || i.request.state === 'acceptee')
  const toggle = (i: SearchResult) => { asked = asked === key(i) ? '' : key(i) }
  $effect(() => { if (asked) return fermableParRetour(() => (asked = '')) })
  const done = () => { version++ }
</script>

<div class="film-page" use:garderPlace>
  <div class="dem">
    <div class="dem-resultats">
      {#if tmdbError}<p class="v-note" role="status">La recherche des titres absents est indisponible pour l’instant : seuls les titres disponibles sont affichés.</p>{/if}
      {#if !text}
        <EtatVide icone="cherche">Cherche un film ou une série dans le champ en haut de la page{canRequest ? ' : s’il manque, tu pourras le demander.' : '.'}</EtatVide>
      {:else if erreur || (loading && !items.length)}
        <Attente {erreur} reessayer={chercher} texte="Recherche de « {text} »…" />
      {:else if !items.length}
        <EtatVide icone="film">Aucun titre ne correspond à « {text} ».</EtatVide>
      {/if}
      {#if groups.present.length}
        <section class="film-section">
          <h2 class="v-titre">Disponibles <span class="v-mono v-mute dem-n">{groups.present.length}</span></h2>
          <ul class="dem-liste">
            {#each groups.present as i (key(i))}
              <li class="dem-ligne" class:ouvert={asked === key(i)}>
                <div class="dem-tete">
                  <a class="dem-art" href={hrefFilms('item', i.id ?? '')} tabindex="-1" aria-hidden="true"><FilmPoster id={i.id ?? ''} title={i.title} image={!!i.poster} /></a>
                  <a class="dem-corps dem-fiche" href={hrefFilms('item', i.id ?? '')}><strong>{i.title}</strong><span class="v-mono v-mute">{meta(i)}</span></a>
                  {#if canRequest && i.kind === 'series'}<Bouton variante="contour" compact aria-expanded={asked === key(i)} onclick={() => toggle(i)}>Demander des saisons</Bouton>{/if}
                  {#if i.kind === 'series'}<a class="plbls-button plbls-button--compact plbls-button--contour dem-ouvrir" href={hrefFilms('item', i.id ?? '')}>Épisodes</a>
                  {:else}<a class="plbls-button plbls-button--compact dem-ouvrir" href={hrefFilms('watch', i.id ?? '')}><Icon name="lecture" size={14} /> Regarder</a>{/if}
                </div>
                {#if asked === key(i)}<RequestForm kind="series" tmdbId={i.tmdb_id} title={i.title} onclose={() => (asked = '')} ondone={done} />{/if}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if groups.absent.length}
        <section class="film-section">
          <h2 class="v-titre">Pas encore disponibles <span class="v-mono v-mute dem-n">{groups.absent.length}</span></h2>
          <ul class="dem-liste">
            {#each groups.absent as i (key(i))}
              <li class="dem-ligne" class:ouvert={asked === key(i)}>
                <div class="dem-tete">
                  <span class="dem-art"><EntractePoster url={i.poster_url} title={i.title} seed={key(i)} /></span>
                  <span class="dem-corps"><strong>{i.title}</strong><span class="v-mono v-mute">{meta(i)}</span></span>
                  {#if pending(i) && i.request && miennes.includes(i.request.id)}
                    <span class="v-tag {stateTone(i.request.state) || 'att'}">Demandé par toi · {stateLabel(i.request.state).toLowerCase()}</span>
                  {:else if pending(i) && i.request}
                    <span class="v-tag {stateTone(i.request.state) || 'att'}">Déjà demandé · {stateLabel(i.request.state).toLowerCase()}</span>
                    {#if canRequest}<Bouton variante="contour" compact aria-expanded={asked === key(i)} onclick={() => toggle(i)}>Me prévenir aussi</Bouton>{/if}
                  {:else if canRequest && i.requestable}
                    <Bouton compact aria-expanded={asked === key(i)} onclick={() => toggle(i)}><Icon name="envoi" size={14} /> Demander</Bouton>
                  {/if}
                </div>
                {#if asked === key(i)}<RequestForm kind={i.kind === 'series' ? 'series' : 'movie'} tmdbId={i.tmdb_id} title={i.title} onclose={() => (asked = '')} ondone={done} />{/if}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      <p class="v-note film-tmdb-note">{TMDB_COURT}</p>
    </div>
    {#if canRequest}<EntracteRequests {version} bind:miennes />{/if}
  </div>
</div>

<style>
  .dem { display: flex; flex-wrap: wrap; align-items: flex-start; gap: var(--espace-8); }
  .dem-resultats { flex: 2 1 480px; min-width: 0; display: flex; flex-direction: column; gap: var(--espace-6); }
  .dem-n { font-size: 13px; font-weight: 400; letter-spacing: 0; }
  .dem-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--espace-2); }
  .dem-ligne { display: flex; flex-direction: column; gap: var(--espace-4); padding: var(--espace-3) var(--espace-4) var(--espace-3) var(--espace-3); border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .dem-ligne.ouvert { padding-bottom: var(--espace-4); box-shadow: 0 0 0 1.5px var(--encre); }
  .dem-tete { display: flex; flex-wrap: wrap; align-items: center; gap: var(--espace-3) var(--espace-4); }
  .dem-art { flex: none; width: 56px; aspect-ratio: 2 / 3; overflow: hidden; border-radius: var(--r-s); }
  .dem-art :global(.film-art-title), .dem-art :global(.film-disc) { display: none; }
  .dem-corps { flex: 1 1 180px; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .dem-corps strong { font-size: 17px; overflow-wrap: anywhere; }
  .dem-ouvrir { text-decoration: none; }
  .dem-fiche { color: inherit; text-decoration: none; }
  .dem-fiche:hover strong { text-decoration: underline; text-underline-offset: 3px; }
  .film-tmdb-note { margin: 0; }
</style>
