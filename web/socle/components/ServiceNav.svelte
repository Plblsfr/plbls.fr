<script lang="ts">
  import type { OngletsService } from '../../plbls/src/lib/ongletsservice'

  let { service, integre = false }: { service: OngletsService; integre?: boolean } = $props()
</script>

{#if !integre}<div class="side-head"><h2 class="v-ell">{service.titre}</h2></div>{/if}
<nav class="side-list" aria-label={service.titre}>
  {#each service.liens as l, i (l.href)}
    {#if l.groupe && l.groupe !== service.liens[i - 1]?.groupe}<div class="side-title">{l.groupe}</div>{/if}
    <a class="nav-item" class:active={l.actif} href={l.href} aria-current={l.actif ? 'page' : undefined}>
      <span class="grow v-ell">{l.label}</span>
      {#if l.alerte && l.compte}<span class="pip" aria-label="{l.compte} en attente">{l.compte > 99 ? '99+' : l.compte}</span>
      {:else if l.compte}<span class="v-mono v-mute">{l.compte}</span>{/if}
      {#if l.nouveau}<span class="sab-pip" role="img" aria-label={l.nouveau}></span>{/if}
    </a>
  {/each}
</nav>
