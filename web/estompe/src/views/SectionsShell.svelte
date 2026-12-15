<script lang="ts">
  import Particules from '../components/evenements/Particules.svelte'
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import FilmsNav from '../sections/entracte/FilmsNav.svelte'
  import FilmsSpace from '../sections/entracte/FilmsSpace.svelte'
  import SillonNav from '../sections/sillon/SillonNav.svelte'
  import SillonSpace from '../sections/sillon/SillonSpace.svelte'
  import SillonMini from '../sections/sillon/SillonMini.svelte'
  import SablierNav from '../sections/sablier/SablierNav.svelte'
  import SablierSpace from '../sections/sablier/SablierSpace.svelte'
  import { sablier } from '../sections/sablier/sablier.svelte'
  import TirelireNav from '../sections/tirelire/TirelireNav.svelte'
  import TirelireSpace from '../sections/tirelire/TirelireSpace.svelte'
  import GriffonNav from '../sections/griffon/GriffonNav.svelte'
  import GriffonSpace from '../sections/griffon/GriffonSpace.svelte'
  import { lecteur } from '../sections/sillon/sillon.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { logout } from '../lib/auth'
  import { app } from '../lib/store.svelte'
  import { tiroirParRetour } from '../lib/retour'

  let nav = $state(false)
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))
  const route = $derived(router.current)
  const films = $derived(route.name === 'films' && app.movies)
  const musique = $derived(route.name === 'musique' && app.musique)
  const stats = $derived(route.name === 'stats' && app.stats)
  const comptes = $derived(route.name === 'tirelire' && app.tirelire)
  const notes = $derived(route.name === 'griffon' && app.griffon)
  const nom = $derived(app.entracteMe?.name ?? app.sillonMe?.name ?? '')
  $effect(() => { if (!films && !musique && !stats && !comptes && !notes) router.go(app.movies ? hrefs.films() : !app.musique && app.griffon ? hrefs.griffon() : hrefs.musique()) })
</script>

<div class="app sections-seules" data-nav={nav ? 'open' : 'closed'}>
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as HTMLElement).closest('a')) nav = false }}>
    <aside class="side">
      {#if stats}<SablierNav />{:else if comptes}<TirelireNav />{:else if notes}<GriffonNav />{:else if musique}<SillonNav />{:else}<FilmsNav />{/if}
      {#if Number(app.movies) + Number(app.musique) + Number(app.stats) + Number(app.tirelire) + Number(app.griffon) > 1}
        <nav class="sections-choix" aria-label="Sections">
          {#if app.movies}<a class="nav-item" class:active={films} href={hrefs.films()} aria-current={films ? 'page' : undefined}><Icon name="entracte" size={18} /><span class="grow v-ell">Entracte · films et séries</span></a>{/if}
          {#if app.musique}<a class="nav-item" class:active={musique} href={hrefs.musique()} aria-current={musique ? 'page' : undefined}><Icon name="note" size={18} /><span class="grow v-ell">Sillon · musique</span></a>{/if}
          {#if app.stats}<a class="nav-item" class:active={stats} href={hrefs.stats()} aria-current={stats ? 'page' : undefined}><Icon name="sablier" size={18} /><span class="grow v-ell">Stats</span>{#if sablier.pastille}<span class="sab-pip" role="img" aria-label="Du nouveau dans Stats"></span>{/if}</a>{/if}
          {#if app.tirelire}<a class="nav-item" class:active={comptes} href={hrefs.tirelire()} aria-current={comptes ? 'page' : undefined}><Icon name="tirelire" size={18} /><span class="grow v-ell">Tirelire · comptes</span></a>{/if}
          {#if app.griffon}<a class="nav-item" class:active={notes} href={hrefs.griffon()} aria-current={notes ? 'page' : undefined}><Icon name="griffon" size={18} /><span class="grow v-ell">Griffon · notes</span></a>{/if}
        </nav>
      {/if}
      <div class="dock-w">
        {#if lecteur.piste}<div class="dock"><SillonMini /></div>{/if}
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
      <SablierSpace section={route.name === 'stats' ? route.section : undefined} id={route.name === 'stats' ? route.id : undefined} detail={route.name === 'stats' ? route.detail : undefined} onmenu={() => (nav = true)} />
    {:else if comptes}
      <TirelireSpace section={route.name === 'tirelire' ? route.section : undefined} id={route.name === 'tirelire' ? route.id : undefined} requete={route.name === 'tirelire' ? route.requete : undefined} onmenu={() => (nav = true)} />
    {:else if notes}
      <GriffonSpace section={route.name === 'griffon' ? route.section : undefined} id={route.name === 'griffon' ? route.id : undefined} requete={route.name === 'griffon' ? route.requete : undefined} onmenu={() => (nav = true)} />
    {:else if musique}
      <SillonSpace section={route.name === 'musique' ? route.section : undefined} id={route.name === 'musique' ? route.id : undefined} onmenu={() => (nav = true)} />
    {:else if films}
      <FilmsSpace section={route.name === 'films' ? route.section : undefined} id={route.name === 'films' ? route.id : undefined} onmenu={() => (nav = true)} />
    {/if}
    {#if lecteur.piste}<div class="sillon-bande"><SillonMini bande /></div>{/if}
  </main>
</div>

<style>
  @media (min-width: 900.02px) { :global(.app.sections-seules) { grid-template-columns: 272px minmax(0, 1fr); } }
  .sections-moi { display: flex; align-items: center; gap: var(--espace-2); padding: var(--espace-2) var(--espace-1) 0; }
  .sections-choix { display: grid; gap: 1px; padding: var(--espace-2) 10px; box-shadow: inset 0 1px 0 var(--trait); }
  .sections-seules .side { display: flex; flex-direction: column; }
  .sections-seules .side :global(.side-list) { flex: 1; min-height: 0; overflow-y: auto; }
</style>
