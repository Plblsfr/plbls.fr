<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import Entete from '../../components/Entete.svelte'
  import FilmDetail from './FilmDetail.svelte'
  import FilmPlayer from './FilmPlayer.svelte'
  import FilmHistory from './FilmHistory.svelte'
  import FilmBadges from './FilmBadges.svelte'
  import FilmsLibrary from './FilmsLibrary.svelte'
  import EntracteSearch from './EntracteSearch.svelte'
  import EntracteAdmin from './EntracteAdmin.svelte'
  import { app } from '../../lib/store.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { films, type Etape } from './films.svelte'
  import { entracte } from './entracte.svelte'

  let { section, id }: { section?: string; id?: string } = $props()

  const droits = $derived(app.entracteMe?.permissions)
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

  const TITRES: Record<string, string> = { movies: 'Films', series: 'Séries', continue: 'Reprendre', search: 'Recherche', requests: 'Mes demandes', seen: 'Historique', badges: 'Badges', badge: 'Badges', item: 'Fiche', admin: 'Administration d’Entracte' }
  const titre = $derived(TITRES[section ?? ''] ?? 'Accueil d’Entracte')
  const prevenir = $derived((demandes || section === 'admin') && entracte.push === 'off')

  const notifier = async () => {
    if (await entracte.enablePush().catch(() => false)) notify.ok('Tu seras prévenu de l’avancée des demandes.')
    else notify.fail('Les notifications ne sont pas disponibles sur cet appareil ou ont été refusées.')
  }
</script>

{#if section === 'watch' && id}
  <FilmPlayer {id} />
{:else}
  {#snippet outils()}<Bouton variante="contour" compact icone="cloche" title="Être prévenu de l’avancée des demandes" onclick={() => void notifier()}>Me prévenir</Bouton>{/snippet}
  <Entete {titre} retour={section === 'continue' ? { label: 'Accueil d’Entracte', href: hrefs.films() } : undefined} outils={prevenir ? outils : undefined}
    recherche={{ label: 'Rechercher un film ou une série', placeholder: 'Un film, une série, même absent du serveur…', maxlength: 100, valeur: films.query, oninput: chercher, onfermer: () => { if (section === 'search') router.go(hrefs.films()) } }} />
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
