<script lang="ts">
  import { Bouton, ChampRecherche, Modal } from '@plbls/ui-svelte'
  import type { Album } from './api'
  import PelliculeImage from './PelliculeImage.svelte'
  import { couverture } from './vues'

  let { albums, onchoisir, oncreer, onclose }: { albums: Album[]; onchoisir: (a: Album) => void; oncreer: () => void; onclose: () => void } = $props()

  let filtre = $state('')
  const plat = (t: string) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
  const visibles = $derived(albums.filter((a) => plat(a.name).includes(plat(filtre.trim()))))
</script>

<Modal title="Ajouter à un album" {onclose}>
  <div class="pel-vers">
    <ChampRecherche label="Chercher un album" placeholder="Chercher un album" bind:valeur={filtre} />
    <ul>
      {#each visibles as a (a.id)}
        {@const c = couverture(a)}
        <li><button type="button" class="v-mi" onclick={() => onchoisir(a)}><span class="pel-vers-couv">{#if c}<PelliculeImage media={c} />{/if}</span><span class="v-ell">{a.name}</span></button></li>
      {:else}<li class="v-note">Aucun album de ce nom.</li>{/each}
    </ul>
  </div>
  {#snippet pied()}
    <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
    <Bouton icone="plus" onclick={oncreer}>Créer un album</Bouton>
  {/snippet}
</Modal>

<style>
  .pel-vers { display: flex; flex-direction: column; gap: 12px; }
  ul { display: flex; flex-direction: column; margin: 0; padding: 0; list-style: none; }
  .v-mi { height: 52px; gap: 12px; }
  .pel-vers-couv { position: relative; flex: none; width: 40px; height: 40px; overflow: hidden; border-radius: var(--r-s); background: var(--papier-2); }
</style>
