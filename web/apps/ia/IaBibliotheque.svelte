<script lang="ts">
  import { Bouton, BoutonIcone, EtatVide, Segments, ctx, menuFrom } from '@plbls/ui-svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { menu } from './actions'
  import { ESPACE_IA, SANS_IMAGES, chercher, productions, type GenreProduction } from './ia'
  import { ia } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import IaVignette from './IaVignette.svelte'

  const GENRES: Record<GenreProduction, string> = { discussion: 'Discussion', image: 'Image', video: 'Vidéo', atelier: 'Atelier' }
  const vues = $derived(ia.vues)

  const toutes = $derived(productions(ia.index, atelier.index.sessions))
  const options = $derived([{ valeur: 'tout' as const, label: 'Tout', compte: toutes.length }, ...(Object.keys(GENRES) as GenreProduction[]).map((g) => ({ valeur: g, label: g === 'discussion' ? 'Discussions' : g === 'image' ? 'Images' : g === 'video' ? 'Vidéos' : 'Atelier', compte: toutes.filter((p) => p.genre === g).length })).filter((o) => o.compte)])
  const visibles = $derived(chercher(vues.filtre === 'tout' ? toutes : toutes.filter((p) => p.genre === vues.filtre), vues.recherche))
  const date = new Intl.DateTimeFormat('fr', { dateStyle: 'medium' })

  void ia.completerRecherche().catch(() => {})

  completerEntete(() => ({ recherche: { label: 'Chercher dans la bibliothèque', placeholder: 'Chercher', valeur: vues.recherche, oninput: (v) => (vues.recherche = v) } }))
</script>

<div class="ia-biblio" use:garderPlace={ia.places}>
  <div class="ia-biblio-outils">
    <Segments label="Filtrer" mode="onglets" apparence="onglets" bind:valeur={vues.filtre} {options} />
  </div>
  {#if visibles.length}
    <ul>
      {#each visibles as p (p.cle)}
        <li use:ctx={() => menu(p)}>
          <a href={hrefs.space(ESPACE_IA, p.section)}><IaVignette {p} /><span class="ia-biblio-dit"><span class="ia-biblio-titre">{p.titre}</span><span class="v-note">{GENRES[p.genre]} · {date.format(p.date)}</span></span></a>
          <BoutonIcone icone="more" label="Actions pour « {p.titre} »" titre="Actions" onclick={(e) => menuFrom(e.currentTarget as HTMLElement, menu(p))} />
        </li>
      {/each}
    </ul>
  {:else if toutes.length}
    <EtatVide icone="cherche" titre="Rien ne correspond" texte="Essaie un autre mot ou un autre filtre." />
  {:else}
    <EtatVide icone="etincelle" titre="Rien pour l’instant" texte="Ce que tu fais avec l’IA se retrouve ici, chiffré sur cet appareil.">
      {#snippet action()}<Bouton onclick={() => { vues.mode = 'discuter'; router.go(hrefs.space(ESPACE_IA)) }}>Poser une question</Bouton>{/snippet}
    </EtatVide>
  {/if}
  {#if ia.etat?.images.disponible === false}<p class="v-note">{SANS_IMAGES}</p>{/if}
</div>

<style>
  .ia-biblio { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--espace-4); width: 100%; max-width: calc(960px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: var(--espace-4); }
  .ia-biblio-outils { flex: none; margin-inline: calc(-1 * var(--espace-4)); padding-inline: var(--espace-4); overflow-x: auto; scrollbar-width: none; }
  .ia-biblio-outils > :global(*) { width: max-content; flex-wrap: nowrap; }
  ul { flex: none; margin: 0; padding: 0; list-style: none; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); overflow: hidden; }
  li { display: flex; align-items: center; gap: 4px; padding-right: 6px; }
  li + li { border-top: 1px solid var(--trait); }
  li:hover { background: var(--surface-2); }
  li a { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--espace-3); min-height: 44px; padding: 8px 4px 8px 12px; color: var(--encre); text-decoration: none; }
  .ia-biblio-dit { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .ia-biblio-titre { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow-wrap: anywhere; line-height: 1.35; }
</style>
