<script lang="ts">
  import { Annonce, Bouton } from '@plbls/ui-svelte'
  import { updater } from '../lib/updater.svelte'

  const etat = $derived(updater.progress ? `${Math.round(updater.progress * 100)} %` : 'Installation…')
</script>

{#if updater.available && !updater.available.force && updater.dismissed !== updater.available.version}
  <Annonce icone="telecharge" onecarter={updater.installing ? undefined : () => (updater.dismissed = updater.available!.version)}>
    Version <strong>{updater.available.version}</strong>
    {#snippet action()}<Bouton compact occupe={updater.installing} onclick={() => updater.install()}>{updater.installing ? etat : 'Mettre à jour'}</Bouton>{/snippet}
  </Annonce>
{/if}
