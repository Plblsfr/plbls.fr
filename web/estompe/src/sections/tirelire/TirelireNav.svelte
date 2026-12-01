<script lang="ts">
  import { router } from '../../lib/route.svelte'
  import { ONGLETS, ongletActif, vueDe } from './vues'

  const route = $derived(router.current)
  const actif = $derived(ongletActif(route.name === 'tirelire' ? vueDe(route.section, route.id) : 'accueil'))
</script>

<div class="side-head"><h2>Tirelire</h2></div>
<nav class="side-list" aria-label="Tirelire">
  {#each ONGLETS as o (o.id)}
    <a class="nav-item" class:active={actif === o.id} href={o.href} aria-current={actif === o.id ? 'page' : undefined}>
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={o.trace}></path></svg>
      <span class="grow truncate">{o.label}</span>
    </a>
  {/each}
</nav>
