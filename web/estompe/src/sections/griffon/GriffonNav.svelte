<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { router } from '../../lib/route.svelte'
  import { LIENS, lienActif, vueDe } from './vues'

  const route = $derived(router.current)
  const actif = $derived(lienActif(route.name === 'griffon' ? vueDe(route.section, route.id) : 'accueil'))
</script>

<div class="side-head"><h2>Griffon</h2></div>
<nav class="side-list" aria-label="Griffon">
  {#each LIENS as l (l.id)}
    <a class="nav-item" class:active={actif === l.id} href={l.href} aria-current={actif === l.id ? 'page' : undefined}>
      <Icon name={l.id === 'notes' ? 'maison' : l.id === 'partages' ? 'gens' : 'corbeille'} size={18} />
      <span class="grow truncate">{l.label}</span>
    </a>
  {/each}
</nav>
