<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import Statut from './Statut.svelte'
</script>

<div class="page">
  <header>
    <a class="marque" href="/"><Icon name="plbls" size={36} /><span>plbls</span></a>
  </header>
  <main><Statut /></main>
</div>

<style>
  .marque { display: inline-flex; align-items: center; gap: 10px; color: var(--encre); font-family: var(--f-titre); font-size: 22px; font-weight: 700; letter-spacing: -0.03em; text-decoration: none; }
  a:focus-visible { outline: var(--focus); outline-offset: 4px; border-radius: var(--r-xs); }
</style>
