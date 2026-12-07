<script lang="ts">
  import { Loader, Icon, Bouton, Alerte } from '@plbls/ui-svelte'

  let { error, retry }: { error: string | null; retry: () => void } = $props()
</script>

{#if !error}
  <Loader size="sm" text="Chargement…" />
{:else}
  <Alerte ton="danger">
    {error}
    {#snippet action()}<Bouton variante="lien" compact onclick={retry}>Réessayer</Bouton>{/snippet}
  </Alerte>
{/if}
