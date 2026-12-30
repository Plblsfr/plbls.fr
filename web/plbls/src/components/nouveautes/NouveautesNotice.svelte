<script lang="ts">
  import { Annonce } from '@plbls/ui-svelte'
  import { nouveautes, titreNote } from '../../../../apps/estompe/lib/nouveautes.svelte'
  import { openSettings } from '../../../../socle/lib/settings.svelte'
</script>

{#if nouveautes.annonce}
  {@const n = nouveautes.annonce}
  <Annonce icone="etincelle" onclick={() => openSettings('nouveautes')} onecarter={() => nouveautes.ecarter(n.id)}>Nouveautés : <strong>{titreNote(n)}</strong></Annonce>
{/if}
