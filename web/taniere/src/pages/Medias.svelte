<script lang="ts">
  import RegieDeposits from '../sections/regie/RegieDeposits.svelte'
  import RegieDownloads from '../sections/regie/RegieDownloads.svelte'
  import RegieHealth from '../sections/regie/RegieHealth.svelte'
  import RegieSheet from '../sections/regie/RegieSheet.svelte'

  let { onglet }: { onglet: string } = $props()
</script>

<div class="ad-dedans">
  {#if onglet === 'telechargements'}<RegieDownloads />
  {:else if onglet === 'depots'}<RegieDeposits />
  {:else if onglet === 'fiche'}<RegieSheet />
  {:else}<RegieHealth />{/if}
</div>
