<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { router, hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { sablier } from './sablier.svelte'
  import { lienSablierActif, liensSablier } from './sablier'

  const route = $derived(router.current)
  const section = $derived(route.name === 'stats' ? route.section : undefined)
  const liens = $derived(liensSablier(sablier.nonVus, !!app.sablierMe?.permissions.admin))
  const actif = (id: string | undefined) => lienSablierActif(id, section, liens)
</script>

<div class="side-head"><h2>Stats</h2></div>
<nav class="side-list" aria-label="Stats">
  {#each liens as l (l.label)}
    <a class="nav-item" class:active={actif(l.id)} href={hrefs.stats(l.id)} aria-current={actif(l.id) ? 'page' : undefined}>
      <Icon name={l.icon} size={18} />
      <span class="grow truncate">{l.label}</span>
      {#if l.nouveau}<span class="sab-pip" role="img" aria-label={l.nouveau}></span>{/if}
    </a>
  {/each}
</nav>
