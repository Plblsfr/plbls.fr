<script lang="ts">
  import { Alerte, Bouton, BoutonIcone } from '@plbls/ui-svelte'
  import { voice } from './voice.svelte'
</script>

{#if voice.error && voice.state === 'connected' && !voice.picker}
  <Alerte ton="attention" icone={voice.micManque ? 'micoff' : undefined} class="vc-alerte">
    {voice.error}
    {#snippet action()}
      {#if voice.micManque}<Bouton variante="contour" compact onclick={() => void voice.toggleMute()}>{voice.micManque === 'refus' ? 'Autoriser le micro' : 'Réessayer'}</Bouton>{/if}
      <BoutonIcone icone="fermer" label="Fermer ce message" taille="sm" tailleIcone={16} onclick={() => voice.effacerErreur()} />
    {/snippet}
  </Alerte>
{/if}
