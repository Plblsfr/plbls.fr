<script lang="ts">
  import { Bouton, EtatVide } from '@plbls/ui-svelte'
  import Avatar from './Avatar.svelte'
  import { blocages } from '../lib/blocages.svelte'

  const personnes = $derived(Object.entries(blocages.liste).sort(([, a], [, b]) => a.localeCompare(b, 'fr')))
</script>

<section class="p-section">
  <h3 class="p-sec">Personnes bloquées</h3>
  <div class="p-carte">
    {#each personnes as [id, pseudo] (id)}
      <div class="p-ligne">
        <Avatar {pseudo} userId={id} size="sm" />
        <strong class="p-grow v-ell">{pseudo}</strong>
        <Bouton variante="contour" compact aria-label="Débloquer {pseudo}" onclick={() => blocages.debloquer(id)}>Débloquer</Bouton>
      </div>
    {:else}
      <EtatVide discret texte="Personne. Tu peux bloquer quelqu’un depuis son profil." />
    {/each}
  </div>
</section>
