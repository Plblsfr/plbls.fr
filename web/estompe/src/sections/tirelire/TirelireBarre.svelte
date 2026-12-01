<script lang="ts">
  import { ONGLETS, type IdOnglet } from './vues'

  let { actif }: { actif: IdOnglet } = $props()
</script>

<nav class="tir-nav-bas" aria-label="Navigation de Tirelire">
  {#each ONGLETS as o (o.id)}
    <a href={o.href} aria-current={actif === o.id ? 'page' : undefined}>
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={o.trace}></path></svg>
      {o.label}
    </a>
  {/each}
</nav>
