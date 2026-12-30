<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { direErreur } from './ia'

  let { brut, texte, libelle = 'Réessayer', reessayer }: { brut: string; texte?: string; libelle?: string; reessayer?: () => unknown } = $props()
  const dit = $derived(direErreur(brut))
</script>

{#if dit}
  <Alerte ton="danger">
    {texte ?? dit.texte}
    {#if dit.detail}<details class="ia-technique"><summary>Détails techniques</summary><p>{dit.detail}</p></details>{/if}
    {#snippet action()}{#if reessayer}<Bouton variante="contour" compact onclick={() => void reessayer?.()}>{libelle}</Bouton>{/if}{/snippet}
  </Alerte>
{/if}
