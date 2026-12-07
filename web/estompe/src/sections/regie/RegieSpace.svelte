<script lang="ts">
  import { Icon, BoutonIcone } from '@plbls/ui-svelte'
  import RegieHealth from './RegieHealth.svelte'
  import RegieDownloads from './RegieDownloads.svelte'
  import RegieDeposits from './RegieDeposits.svelte'
  import RegieSheet from './RegieSheet.svelte'

  let { section, onmenu }: { section?: string; onmenu: () => void } = $props()
</script>

<header class="main-head main-head--service">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <h1>Régie</h1>
</header>
{#if section === 'downloads'}
  <RegieDownloads />
{:else if section === 'deposits'}
  <RegieDeposits />
{:else if section === 'sheet'}
  <RegieSheet />
{:else}
  <RegieHealth />
{/if}
