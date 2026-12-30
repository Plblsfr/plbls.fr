<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { poserEntete } from '../../socle/lib/entete.svelte'
  import { tiroirOuvert, tiroirParRetour } from '../../socle/lib/retour'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { tiroirTactile } from '../../socle/lib/tiroirtactile'
  import IaNav from './IaNav.svelte'
  import IaPage from './IaPage.svelte'

  const section = $derived(router.current.name === 'space' ? router.current.section : undefined)
  let nav = $state(false)
  poserEntete({ menu: () => (nav = true) })
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))
  $effect(() => { if (nav) return tiroirOuvert(() => (nav = false)) })
</script>

<div class="app ia-seul" use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }} data-nav={nav ? 'open' : 'closed'}>
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as HTMLElement).closest('a')) nav = false }}>
    <aside class="side">
      <div class="ia-seul-retour"><a class="nav-item" href={hrefs.home()}><Icon name="gauche" size={18} /><span class="grow v-ell">Retour à Plbls</span></a></div>
      <IaNav />
    </aside>
  </div>
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>
  <main class="main" id="main" tabindex="-1"><IaPage {section} /></main>
</div>

<style>
  @media (min-width: 900.02px) { .ia-seul { grid-template-columns: 272px minmax(0, 1fr); } }
  .ia-seul .side { display: flex; flex-direction: column; }
  .ia-seul .side :global(.side-list) { flex: 1; min-height: 0; }
  .ia-seul-retour { padding: var(--espace-2) 10px 0; }
</style>
