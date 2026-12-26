<script lang="ts">
  import Entete from '../../components/Entete.svelte'
  import RegieHealth from './RegieHealth.svelte'
  import RegieDownloads from './RegieDownloads.svelte'
  import RegieDeposits from './RegieDeposits.svelte'
  import RegieSheet from './RegieSheet.svelte'

  let { section }: { section?: string } = $props()
</script>

<Entete />
{#if section === 'downloads'}
  <RegieDownloads />
{:else if section === 'deposits'}
  <RegieDeposits />
{:else if section === 'sheet'}
  <RegieSheet />
{:else}
  <RegieHealth />
{/if}
