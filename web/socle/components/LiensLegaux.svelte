<script lang="ts">
  import { lienPublic } from '../lib/config'

  const LIENS = [['cgu.html', 'Conditions'], ['confidentialite.html', 'Confidentialité'], ['mentions-legales.html', 'Mentions légales']]
</script>

<nav class="liens-legaux" aria-label="Informations légales">
  {#each LIENS as [page, nom] (page)}<a href={lienPublic(page)} target="_blank" rel="noopener noreferrer">{nom}</a>{/each}
</nav>

<style>
  .liens-legaux { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 12px; }
  a { padding: 4px 0; color: var(--gris); text-underline-offset: 2px; }
  a:hover { color: var(--encre); }
  a:focus-visible { outline: none; border-radius: 2px; box-shadow: var(--anneau); }
</style>
