<script lang="ts">
  import type { Media } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { parAnciennete } from './vues'

  let { medias, onouvrir }: { medias: Media[]; onouvrir: (m: Media, liste: Media[]) => void } = $props()

  const groupes = $derived(parAnciennete(medias))
</script>

{#if groupes.length}
  <section class="pel-souvenirs" aria-label="Souvenirs">
    <h2 class="pel-sous-titre">Ce jour-là</h2>
    <ul>
      {#each groupes as g (g.titre)}
        <li>
          <button type="button" class="pel-souvenir" onclick={() => onouvrir(g.medias[0], g.medias)}>
            <PelliculeImage media={g.medias[0]} variante={g.medias[0].preview ? 'preview' : 'thumbnail'} />
            <span>{g.titre}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}
