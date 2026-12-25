<script lang="ts">
  import { BoutonIcone, ChampRecherche, EtatVide, Etiquette, Segments } from '@plbls/ui-svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { ESPACE_IA, productions, type GenreProduction } from './ia'
  import { ia } from './ia.svelte'
  import { atelier } from './atelier.svelte'

  let { onmenu }: { onmenu: () => void } = $props()

  const GENRES: Record<GenreProduction, string> = { discussion: 'Discussion', image: 'Image', video: 'Vidéo', atelier: 'Atelier' }
  const vues = $derived(ia.vues)

  const toutes = $derived(productions(ia.index, atelier.index.sessions))
  const options = $derived([{ valeur: 'tout' as const, label: 'Tout', compte: toutes.length }, ...(Object.keys(GENRES) as GenreProduction[]).map((g) => ({ valeur: g, label: g === 'discussion' ? 'Discussions' : g === 'image' ? 'Images' : g === 'video' ? 'Vidéos' : 'Atelier', compte: toutes.filter((p) => p.genre === g).length })).filter((o) => o.compte)])
  const visibles = $derived(toutes.filter((p) => (vues.filtre === 'tout' || p.genre === vues.filtre) && p.titre.toLowerCase().includes(vues.recherche.trim().toLowerCase())))
  const date = new Intl.DateTimeFormat('fr', { dateStyle: 'medium' })
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t"><h1 class="v-ell">Bibliothèque</h1></div>
</header>

<div class="ia-biblio" use:garderPlace={ia.places}>
  <div class="ia-biblio-outils">
    <Segments label="Filtrer" mode="onglets" apparence="onglets" bind:valeur={vues.filtre} {options} />
    <ChampRecherche label="Chercher dans les titres et les descriptions" bind:valeur={vues.recherche} />
  </div>
  {#if visibles.length}
    <ul>
      {#each visibles as p (p.cle)}
        <li><a href={hrefs.space(ESPACE_IA, p.section)}><Etiquette>{GENRES[p.genre]}</Etiquette><span class="grow v-ell">{p.titre}</span><span class="v-note">{date.format(p.date)}</span></a></li>
      {/each}
    </ul>
  {:else}
    <EtatVide icone="etincelle" titre={toutes.length ? 'Rien ne correspond' : 'Rien pour l’instant'} texte={toutes.length ? 'Essaie un autre mot ou un autre filtre.' : 'Discussions, images, vidéos et sessions de l’Atelier apparaîtront ici. Tout reste chiffré sur cet appareil.'} />
  {/if}
</div>

<style>
  .ia-biblio { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); width: 100%; max-width: calc(960px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: var(--espace-4); }
  .ia-biblio-outils { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--espace-3); }
  ul { flex: none; margin: 0; padding: 0; list-style: none; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); overflow: hidden; }
  li + li { border-top: 1px solid var(--trait); }
  li a { display: flex; align-items: center; gap: var(--espace-3); min-height: 44px; padding: 8px 14px; color: var(--encre); text-decoration: none; }
  li a:hover { background: var(--surface-2); }
</style>
