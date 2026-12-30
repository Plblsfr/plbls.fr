<script lang="ts">
  import RegieCrossSeeds from '../sections/regie/RegieCrossSeeds.svelte'
  import RegieDeposits from '../sections/regie/RegieDeposits.svelte'
  import RegieDownloads from '../sections/regie/RegieDownloads.svelte'
  import RegieSheet from '../sections/regie/RegieSheet.svelte'
  import RegieTools from '../sections/regie/RegieTools.svelte'

  let { onglet }: { onglet: string } = $props()
</script>

{#if onglet === 'telechargements'}<RegieDownloads />
{:else if onglet === 'cross-seeds'}<RegieCrossSeeds />
{:else if onglet === 'depots'}<div class="ad-dedans"><RegieDeposits /></div>
{:else if onglet === 'fiche'}<div class="ad-dedans"><RegieSheet /></div>
{:else}<RegieTools />{/if}
