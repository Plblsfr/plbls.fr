<script lang="ts">
  import { BoutonIcone, ChampRecherche } from '@plbls/ui-svelte'
  import FilmDetail from './FilmDetail.svelte'
  import FilmPlayer from './FilmPlayer.svelte'
  import FilmHistory from './FilmHistory.svelte'
  import FilmBadges from './FilmBadges.svelte'
  import FilmsLibrary from './FilmsLibrary.svelte'
  import EntracteSearch from './EntracteSearch.svelte'
  import EntracteAdmin from './EntracteAdmin.svelte'
  import { app } from '../../lib/store.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { films, type Etape } from './films.svelte'
  import { rubriqueActive, rubriques } from './entracte'

  let { section, id, onmenu }: { section?: string; id?: string; onmenu: () => void } = $props()

  const droits = $derived(app.entracteMe?.permissions)
  const links = $derived(rubriques(droits, films))
  const demandes = $derived(section === 'search' || (section === 'requests' && !!droits?.request))

  function chercher(texte: string) {
    films.query = texte
    if (texte.trim() && !demandes) router.go(hrefs.films('search'))
  }

  let avant = false
  $effect(() => {
    if (avant && !demandes) films.query = ''
    avant = demandes
  })
  let etape: Etape | null = null
  $effect(() => {
    const vers = { section, admin: !!droits?.admin }
    void films.naviguer(etape, vers).catch(() => {})
    etape = vers
  })

  let barre = $state<HTMLElement>()
  $effect(() => {
    section
    links.length
    barre?.querySelector('[aria-current="page"]')?.scrollIntoView?.({ block: 'nearest', inline: 'center' })
  })
</script>

{#if section === 'watch' && id}
  <FilmPlayer {id} />
{:else}
  <header class="main-head film-head">
    <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
    <h1>Entracte</h1>
    <ChampRecherche class="film-search film-search--tete" label="Rechercher un film ou une série" placeholder="Un film, une série, même absent du serveur…" maxlength={100} valeur={films.query} oninput={chercher} />
  </header>
  <nav bind:this={barre} class="film-rubriques" aria-label="Rubriques d’Entracte">
    {#each links as l (l.label)}
      {@const actif = rubriqueActive(l.id, section)}
      <a class="film-rubrique" class:active={actif} href={hrefs.films(l.id)} aria-current={actif ? 'page' : undefined}>{l.label}{#if l.alerte}<span class="film-rubrique-n">{l.count}</span>{/if}</a>
    {/each}
  </nav>
  {#if section === 'item' && id}
    <FilmDetail {id} />
  {:else if demandes}
    <EntracteSearch />
  {:else if section === 'admin' && droits?.admin}
    <EntracteAdmin />
  {:else if section === 'seen'}
    <FilmHistory />
  {:else if section === 'badges' || section === 'badge'}
    <FilmBadges cle={section === 'badge' ? id : undefined} />
  {:else}
    <FilmsLibrary {section} />
  {/if}
{/if}
