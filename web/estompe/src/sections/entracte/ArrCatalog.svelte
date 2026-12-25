<script lang="ts">
  import { Attente, Icon, EtatVide, Segments, ChampRecherche, Bouton } from '@plbls/ui-svelte'
  import { entracteApi } from '../../lib/api'
  import { messageOf } from '../../lib/ui'
  import { router } from '../../lib/route.svelte'
  import ArrAdd from './ArrAdd.svelte'
  import { bytes, filterTitles, serviceName, serviceOf, titleLabel, titleState, type ArrError, type ArrQueueItem, type ArrService, type ArrTitle, type CatalogFilter } from './arr'
  import type { RequestKind, SearchResult } from './entracte'

  let { titles, errors, panne = '', queue, onsheet, onreload }: { titles: ArrTitle[] | null; errors: ArrError[]; panne?: string; queue: ArrQueueItem[]; onsheet: (service: ArrService, id: number) => void; onreload: () => unknown } = $props()

  const PAS = 60
  let q = $state('')
  let results = $state<SearchResult[] | null>(null)
  let searching = $state(false)
  let panneRecherche = $state('')
  let adding = $state<{ kind: RequestKind; tmdbId: number; title: string } | null>(null)
  const filtre = $derived({ service: router.parametre('type'), state: router.parametre('etat'), text: router.parametre('q') } as CatalogFilter)
  let limite = $state(PAS)

  const visibles = $derived(filterTitles(titles ?? [], filtre))
  const compte = (s: ArrService) => (titles ?? []).filter((t) => t.service === s).length
  const connu = (r: SearchResult) => (titles ?? []).find((t) => t.service === serviceOf(r.kind === 'movie' ? 'movie' : 'series') && t.tmdb_id === r.tmdb_id)
  $effect(() => { void filtre.service; void filtre.state; void filtre.text; limite = PAS })

  async function find() {
    const texte = q.trim()
    if (texte.length < 2) return
    searching = true
    results = null
    try {
      results = (await entracteApi.search(texte)).items.filter((r) => r.kind !== 'episode')
      panneRecherche = ''
    } catch (e) { panneRecherche = messageOf(e, 'La recherche ne répond pas.') } finally { searching = false }
  }
</script>

<section class="film-section">
  <h2 class="v-titre">Ajouter un titre</h2>
  <form class="film-filters" onsubmit={(e) => { e.preventDefault(); void find() }}>
    <ChampRecherche class="film-search cat-cherche" label="Film ou série à ajouter" placeholder="Un film ou une série à ajouter à Radarr ou Sonarr" maxlength={100} bind:valeur={q} />
    <Bouton compact type="submit" disabled={searching || q.trim().length < 2}>Chercher</Bouton>
  </form>
  {#if searching || panneRecherche}
    <Attente erreur={panneRecherche} reessayer={find} texte="Recherche…" />
  {:else if results}
    {#if !results.length}
      <p class="v-note">Aucun film ni série de ce nom.</p>
    {:else}
      <ul class="adm-list">
        {#each results.slice(0, 12) as r (`${r.kind}:${r.tmdb_id}`)}
          {@const deja = connu(r)}
          <li class="adm-item">
            <span class="grow adm-body"><strong>{r.title}{r.year ? ` (${r.year})` : ''}</strong><span class="v-note">{r.kind === 'movie' ? 'Film' : 'Série'}{deja ? ` · déjà dans ${serviceName(deja.service)}` : r.present ? ' · dans la bibliothèque' : ''}</span></span>
            {#if deja}
              <Bouton variante="contour" compact aria-label={`Gérer ${r.title}`} onclick={() => onsheet(deja.service, deja.id)}>Gérer</Bouton>
            {:else}
              <Bouton compact aria-label={`Ajouter ${r.title}`} onclick={() => (adding = { kind: r.kind === 'movie' ? 'movie' : 'series', tmdbId: r.tmdb_id, title: r.title })}><Icon name="plus" size={14} /> Ajouter…</Bouton>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<section class="film-section">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Catalogue géré</h2>
    <Segments class="adm-filtres" label="Type" valeur={filtre.service} onchange={(v) => router.regler({ type: v })} options={[{ valeur: '', label: 'Tout', compte: titles?.length ?? 0 }, { valeur: 'radarr', label: 'Films', compte: compte('radarr') }, { valeur: 'sonarr', label: 'Séries', compte: compte('sonarr') }]} />
    <Segments class="adm-filtres" label="État" valeur={filtre.state} onchange={(v) => router.regler({ etat: v })} options={[{ valeur: '', label: 'Tous' }, { valeur: 'missing', label: 'Manquants' }, { valeur: 'unmonitored', label: 'Non surveillés' }]} />
    <ChampRecherche class="film-search" label="Filtrer par titre" placeholder="Titre" maxlength={100} bind:valeur={() => filtre.text, (v) => router.regler({ q: v })} />
  </div>
  {#each errors as e (e.service)}<p class="v-note adm-err" role="alert"><Icon name="alerte" size={14} /> {serviceName(e.service)} ne répond pas : {e.message}</p>{/each}
  {#if !titles}
    <Attente erreur={panne} reessayer={onreload} texte="Lecture du catalogue…" />
  {:else if !visibles.length}
    <EtatVide icone="film">Aucun titre.</EtatVide>
  {:else}
    <ul class="adm-list">
      {#each visibles.slice(0, limite) as t (`${t.service}:${t.id}`)}
        {@const etat = titleState(t, queue)}
        <li class="adm-item">
          <span class="grow adm-body"><strong>{titleLabel(t)}</strong>
            <span class="v-note">{t.service === 'radarr' ? 'Film' : `Série · ${t.episode_files ?? 0} épisode${(t.episode_files ?? 0) > 1 ? 's' : ''} sur ${t.episodes ?? 0}`}{t.monitored ? '' : ' · non surveillé'}</span>
          </span>
          <span class="v-tag {etat.tone}">{etat.label}</span>
          <span class="adm-mono cat-taille">{bytes(t.size)}</span>
          <Bouton variante="contour" compact aria-label={`Gérer ${t.title}`} onclick={() => onsheet(t.service, t.id)}>Gérer</Bouton>
        </li>
      {/each}
    </ul>
    {#if visibles.length > limite}
      <button class="plbls-button plbls-button--compact plbls-button--contour cat-plus" onclick={() => (limite += PAS)}>Afficher plus ({visibles.length - limite} restants)</button>
    {/if}
  {/if}
</section>
{#if adding}<ArrAdd kind={adding.kind} tmdbId={adding.tmdbId} title={adding.title} onclose={() => (adding = null)} ondone={() => { results = null; q = ''; onreload() }} />{/if}

<style>
  :global(.cat-cherche) { flex: 1 1 320px; max-width: 560px; }
  .cat-taille { flex: 0 0 72px; text-align: right; }
  .cat-plus { align-self: center; }
</style>
