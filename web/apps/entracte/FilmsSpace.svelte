<script lang="ts">
  import Entete from '../../socle/components/Entete.svelte'
  import FilmDetail from './FilmDetail.svelte'
  import FilmPlayer from './FilmPlayer.svelte'
  import FilmHistory from './FilmHistory.svelte'
  import FilmBadges from './FilmBadges.svelte'
  import FilmsCatalogue from './FilmsCatalogue.svelte'
  import FilmsLibrary from './FilmsLibrary.svelte'
  import EntracteSearch from './EntracteSearch.svelte'
  import EntracteAdmin from './EntracteAdmin.svelte'
  import FilmReglages from './FilmReglages.svelte'
  import { entracte } from './entracte.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefFilms } from './adresses'
  import { films, type Etape } from './films.svelte'
  import { hrefRecherche } from './entracte'

  let { section, id }: { section?: string; id?: string } = $props()

  const etroit = typeof matchMedia === 'function' && matchMedia('(max-width: 720px)').matches
  const droits = $derived(entracte.moi?.permissions)
  const demandes = $derived(section === 'search' || (section === 'requests' && !!droits?.request))

  function chercher(texte: string) {
    if (demandes) router.regler({ q: texte })
    else if (texte.trim()) router.go(hrefRecherche(texte))
  }

  let etape: Etape | null = null
  $effect(() => {
    const vers = { section, admin: !!droits?.admin }
    void films.naviguer(etape, vers).catch(() => {})
    etape = vers
  })

  const TITRES: Record<string, string> = { catalogue: 'Catalogue', movies: 'Films', series: 'Séries', continue: 'Reprendre', search: 'Recherche', requests: 'Mes demandes', seen: 'Historique', badges: 'Badges', badge: 'Badges', item: 'Fiche', reglages: 'Réglages', admin: 'Administration d’Entracte' }
  const titre = $derived(TITRES[section ?? ''] ?? 'Accueil d’Entracte')
</script>

{#if section === 'watch' && id}
  <FilmPlayer {id} />
{:else}
  <Entete {titre} retour={section === 'continue' ? { label: 'Accueil d’Entracte', href: hrefFilms() } : undefined}
    recherche={{ label: 'Rechercher un film ou une série', placeholder: etroit ? 'Un film, une série…' : 'Un film, une série, même s’il manque…', maxlength: 100, valeur: demandes ? router.parametre('q') : '', oninput: chercher, onfermer: () => { if (section === 'search') router.remonter(hrefFilms()) } }} />
  {#if section === 'item' && id}
    <FilmDetail {id} />
  {:else if demandes}
    <EntracteSearch />
  {:else if section === 'admin' && droits?.admin}
    <EntracteAdmin />
  {:else if section === 'reglages'}
    <FilmReglages />
  {:else if section === 'seen'}
    <FilmHistory />
  {:else if section === 'badges' || section === 'badge'}
    <FilmBadges cle={section === 'badge' ? id : undefined} />
  {:else if section === 'catalogue'}
    <FilmsCatalogue />
  {:else}
    <FilmsLibrary {section} />
  {/if}
{/if}
