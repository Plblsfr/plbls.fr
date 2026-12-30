<script lang="ts">
  import { Attente, EtatVide } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { nouveautes } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import NoteVersion from './NoteVersion.svelte'

  async function lire() {
    if (!nouveautes.chargees) await nouveautes.load()
    await nouveautes.marquerVues()
  }
  onMount(() => { void lire() })
</script>

<div class="nvs">
  <p class="v-note">Ce qui change dans Plbls, de la mise à jour la plus récente à la plus ancienne.</p>
  {#each nouveautes.entries as n, i (n.id)}
    {#if i === 1}<h3 class="v-eyebrow nvs-prec">Versions précédentes</h3>{/if}
    <NoteVersion note={n} nouvelle={nouveautes.estNouvelle(i)} vedette={i === 0} />
  {:else}
    {#if nouveautes.chargees}<EtatVide icone="info">Aucune nouveauté pour le moment.</EtatVide>{:else}<Attente erreur={nouveautes.erreur} reessayer={lire} texte="Lecture des nouveautés…" />{/if}
  {/each}
</div>

<style>
  .nvs { display: flex; flex-direction: column; gap: 12px; max-width: 760px; }
  .nvs > p { margin: 0; }
  .nvs-prec { margin: 14px 0 0; font-weight: 400; }
</style>
