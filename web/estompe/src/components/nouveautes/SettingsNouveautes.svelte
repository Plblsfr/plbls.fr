<script lang="ts">
  import { onMount } from 'svelte'
  import { nouveautes } from '../../lib/nouveautes.svelte'
  import NoteVersion from './NoteVersion.svelte'

  onMount(() => {
    void (async () => {
      if (!nouveautes.chargees) await nouveautes.load()
      await nouveautes.marquerVues()
    })()
  })
</script>

<div class="nvs">
  <p class="v-note">Ce qui change dans Estompe, de la mise à jour la plus récente à la plus ancienne.</p>
  {#each nouveautes.entries as n, i (n.id)}
    <NoteVersion note={n} nouvelle={nouveautes.estNouvelle(i)} />
  {:else}
    <p class="v-note">{nouveautes.chargees ? 'Aucune note de version pour le moment.' : 'Chargement…'}</p>
  {/each}
</div>

<style>
  .nvs { display: flex; flex-direction: column; gap: 14px; max-width: 720px; }
  .nvs > p { margin: 0; }
</style>
