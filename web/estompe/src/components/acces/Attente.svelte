<script lang="ts">
  import { Loader, Icon, Bouton } from '@plbls/ui-svelte'

  let { error, retry }: { error: string | null; retry: () => void } = $props()
</script>

{#if !error}
  <Loader size="sm" text="Chargement…" />
{:else}
  <div class="v-alert dgr" role="alert">
    <Icon name="alerte" size={18} />
    <span class="grow">{error}</span>
    <Bouton variante="lien" compact onclick={retry}>Réessayer</Bouton>
  </div>
{/if}
