<script lang="ts">
  import Particules from '../components/evenements/Particules.svelte'
  import EspaceDiffere from '../components/EspaceDiffere.svelte'
  import { ESPACES } from '../lib/espaces'
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import FilmsNav from '../sections/entracte/FilmsNav.svelte'
  import SablierNav from '../sections/sablier/SablierNav.svelte'
  import { sablier } from '../sections/sablier/sablier.svelte'
  import TirelireNav from '../sections/tirelire/TirelireNav.svelte'
  import GriffonNav from '../sections/griffon/GriffonNav.svelte'
  import SansAcces from './SansAcces.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { logout } from '../lib/auth'
  import { app } from '../lib/store.svelte'
  import { tiroirOuvert, tiroirParRetour } from '../lib/retour'
  import { tiroirTactile } from '../lib/tiroirtactile'

  let nav = $state(false)
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))
  $effect(() => { if (nav) return tiroirOuvert(() => (nav = false)) })
  const route = $derived(router.current)
  const films = $derived(route.name === 'films' && app.movies)
  const stats = $derived(route.name === 'stats' && app.stats)
  const comptes = $derived(route.name === 'tirelire' && app.tirelire)
  const notes = $derived(route.name === 'griffon' && app.griffon)
  const nom = $derived(app.entracteMe?.name ?? '')
  const manque = $derived(app.manque(route.name))
  $effect(() => { if (!manque && !films && !stats && !comptes && !notes) router.remplacer(!app.movies && app.griffon ? hrefs.griffon() : hrefs.films()) })
</script>

<div class="app sections-seules" use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }} data-nav={nav ? 'open' : 'closed'}>
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as HTMLElement).closest('a')) nav = false }}>
    <aside class="side">
      {#if stats}<SablierNav />{:else if comptes}<TirelireNav />{:else if notes}<GriffonNav />{:else}<FilmsNav />{/if}
      {#if Number(app.movies) + Number(app.stats) + Number(app.tirelire) + Number(app.griffon) > 1}
        <nav class="sections-choix" aria-label="Sections">
          {#if app.movies}<a class="nav-item" class:active={films} href={hrefs.films()} aria-current={films ? 'page' : undefined}><Icon name="entracte" size={18} /><span class="grow v-ell">Entracte · films et séries</span></a>{/if}
          {#if app.stats}<a class="nav-item" class:active={stats} href={hrefs.stats()} aria-current={stats ? 'page' : undefined}><Icon name="stats" size={18} /><span class="grow v-ell">Stats</span>{#if sablier.pastille}<span class="sab-pip" role="img" aria-label="Du nouveau dans Stats"></span>{/if}</a>{/if}
          {#if app.tirelire}<a class="nav-item" class:active={comptes} href={hrefs.tirelire()} aria-current={comptes ? 'page' : undefined}><Icon name="comptes" size={18} /><span class="grow v-ell">Tirelire · comptes</span></a>{/if}
          {#if app.griffon}<a class="nav-item" class:active={notes} href={hrefs.griffon()} aria-current={notes ? 'page' : undefined}><Icon name="notes" size={18} /><span class="grow v-ell">Griffon · notes</span></a>{/if}
        </nav>
      {/if}
      <div class="dock-w">
        <div class="sections-moi">
          <span class="v-note grow v-ell">{nom}</span>
          <Bouton variante="contour" compact onclick={() => logout()}><Icon name="sortie" size={14} /> Se déconnecter</Bouton>
        </div>
      </div>
    </aside>
  </div>
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>
  <main class="main" id="main" tabindex="-1">
    <Particules />
    {#if stats}
      <EspaceDiffere charger={ESPACES.sablier} service="stats" section={route.name === 'stats' ? route.section : undefined} id={route.name === 'stats' ? route.id : undefined} detail={route.name === 'stats' ? route.detail : undefined} onmenu={() => (nav = true)} />
    {:else if comptes}
      <EspaceDiffere charger={ESPACES.tirelire} service="tirelire" section={route.name === 'tirelire' ? route.section : undefined} id={route.name === 'tirelire' ? route.id : undefined} requete={route.name === 'tirelire' ? route.requete : undefined} onmenu={() => (nav = true)} />
    {:else if notes}
      <EspaceDiffere charger={ESPACES.griffon} service="griffon" section={route.name === 'griffon' ? route.section : undefined} id={route.name === 'griffon' ? route.id : undefined} requete={route.name === 'griffon' ? route.requete : undefined} onmenu={() => (nav = true)} />
    {:else if films}
      <EspaceDiffere charger={ESPACES.films} service="movies" section={route.name === 'films' ? route.section : undefined} id={route.name === 'films' ? route.id : undefined} onmenu={() => (nav = true)} />
    {:else if manque}
      <SansAcces nom={route.name} onmenu={() => (nav = true)} />
    {/if}
  </main>
</div>

<style>
  @media (min-width: 900.02px) { :global(.app.sections-seules) { grid-template-columns: 272px minmax(0, 1fr); } }
  .sections-moi { display: flex; align-items: center; gap: var(--espace-2); padding: var(--espace-2) var(--espace-1) 0; }
  .sections-choix { display: grid; gap: 1px; padding: var(--espace-2) 10px; box-shadow: inset 0 1px 0 var(--trait); }
  .sections-seules .side { display: flex; flex-direction: column; }
  .sections-seules .side :global(.side-list) { flex: 1; min-height: 0; overflow-y: auto; }
</style>
