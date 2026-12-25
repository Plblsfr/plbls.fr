<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { poserEntete } from '../../lib/entete.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import IaNav from './IaNav.svelte'
  import IaPage from './IaPage.svelte'

  const section = $derived(router.current.name === 'space' ? router.current.section : undefined)
  let menu = $state(false)
  poserEntete({ menu: () => (menu = !menu) })
  $effect(() => { if (menu) return fermableParRetour(() => (menu = false)) })
</script>

<div class="ia-seul" data-menu={menu ? 'ouvert' : 'ferme'}>
  <aside class="ia-seul-nav" onclick={() => (menu = false)} role="presentation">
    <a class="nav-item" href={hrefs.home()}><Icon name="gauche" size={18} /><span class="grow v-ell">Retour à Plbls</span></a>
    <IaNav />
  </aside>
  <main class="ia-seul-page"><IaPage {section} /></main>
</div>

<style>
  .ia-seul { height: 100%; display: grid; grid-template-columns: 260px minmax(0, 1fr); background: var(--papier); }
  .ia-seul-nav { overflow-y: auto; padding: var(--espace-2); border-right: 1px solid var(--trait); background: var(--papier-2); }
  .ia-seul-page { min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  @media (max-width: 900px) {
    .ia-seul { grid-template-columns: minmax(0, 1fr); }
    .ia-seul-nav { position: fixed; inset: 0 30% 0 0; z-index: 5; transform: translateX(-100%); transition: transform var(--d) var(--sortie); }
    .ia-seul[data-menu='ouvert'] .ia-seul-nav { transform: none; }
  }
</style>
