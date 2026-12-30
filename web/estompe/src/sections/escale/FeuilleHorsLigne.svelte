<script lang="ts">
  import { hrefVoyages } from './adresses'
  import { depotPour, lireIndex, type VoyageGarde } from './depot'
  import FeuilleDeRoute from './FeuilleDeRoute.svelte'

  let { id }: { id: string } = $props()
  const index = lireIndex()
  let garde = $state.raw<VoyageGarde | null>(null)
  $effect(() => {
    const cible = id
    if (index) void depotPour(index.compte).lire(cible).then((v) => { if (cible === id) garde = v })
  })
</script>

{#if garde}<div class="voy-page hors-ligne-feuille"><div class="voy-page-col voy-page-col--large"><FeuilleDeRoute voyage={garde} gardeAt={garde.garde_at} retour={hrefVoyages()} /></div></div>{/if}

<style>
  .hors-ligne-feuille { height: 100%; }
</style>
