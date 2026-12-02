<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { notify } from '../../lib/ui'
  import { dateHeure, nomAction, quaiApi, type EntreeJournal } from './quai'

  let entrees = $state.raw<EntreeJournal[] | null>(null)
  let suite = $state<number | null>(null)
  let cible = $state('')
  let failed = $state(false)
  let loading = $state(false)

  async function load(plus = false) {
    loading = true
    try {
      const j = await quaiApi.journal(plus ? (suite ?? undefined) : undefined, cible.trim() || undefined)
      entrees = plus ? [...(entrees ?? []), ...j.entries] : j.entries
      suite = j.next
      failed = false
    } catch (e) { failed = true; notify.error(e, 'Le journal est indisponible') } finally { loading = false }
  }
  $effect(() => { void load() })
</script>

<div class="film-page qa-page">
  <div class="film-filters">
    <h2 class="v-titre film-filters-title">Journal d’audit</h2>
    <form class="qa-filtre-journal" onsubmit={(e) => { e.preventDefault(); void load() }}>
      <input class="plbls-input" type="search" aria-label="Filtrer par cible" placeholder="service:nom, vault:commun…" bind:value={cible} />
      <button class="plbls-button plbls-button--compact plbls-button--contour" disabled={loading}><Icon name="actualise" size={14} /> Actualiser</button>
    </form>
  </div>
  {#if !entrees}
    {#if failed}<div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">Le journal n’a pas pu être lu.</p></div>{:else}<Loader />{/if}
  {:else if !entrees.length}
    <p class="v-note">Aucune entrée.</p>
  {:else}
    <div class="qa-table-cadre">
      <table class="qa-table qa-journal">
        <thead><tr><th scope="col">Quand</th><th scope="col">Qui</th><th scope="col">Action</th><th scope="col">Cible</th><th scope="col">Résultat</th></tr></thead>
        <tbody>
          {#each entrees as e (e.id)}
            <tr>
              <td class="qa-nowrap">{dateHeure(e.at)}</td>
              <td>{e.name || e.sub}</td>
              <td>{nomAction(e.action)}<div class="v-mono qa-petit">{e.action}</div></td>
              <td class="v-mono">{e.target}</td>
              <td><span class="v-tag {e.result === 'ok' ? 'ok' : 'dgr'}">{e.result === 'ok' ? 'Accepté' : 'Refusé'}</span>{#if e.message}<div class="qa-petit">{e.message}</div>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if suite}<button class="plbls-button plbls-button--compact plbls-button--discret" disabled={loading} onclick={() => void load(true)}>Plus ancien</button>{/if}
  {/if}
</div>

<style>
  .qa-filtre-journal { display: flex; gap: var(--espace-2); align-items: center; flex-wrap: wrap; }
  .qa-filtre-journal input { width: 240px; border-radius: var(--r-p); }
  .qa-journal { min-width: 720px; }
  .qa-nowrap { white-space: nowrap; }
</style>
