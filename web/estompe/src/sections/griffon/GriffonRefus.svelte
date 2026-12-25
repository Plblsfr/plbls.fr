<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import type { RefusFichier } from './depot'

  let { refus, reessayer, retirer }: { refus: RefusFichier; reessayer?: () => void; retirer?: () => void } = $props()
</script>

<Alerte ton="danger" class="grf-refus" titre="« {refus.nom} » n’est pas joint">
  {refus.raison}
  {#snippet action()}
    {#if reessayer && refus.reessayer}<Bouton variante="contour" compact onclick={reessayer}>Réessayer</Bouton>{/if}
    {#if retirer}<Bouton variante="contour" compact onclick={retirer}>Retirer</Bouton>{/if}
  {/snippet}
</Alerte>
