<script lang="ts">
  import { Modal } from '@plbls/ui-svelte'
  import { preuve } from '../lib/preuve.svelte'
  import Deverrouiller from './Deverrouiller.svelte'

  let { nom }: { nom: string } = $props()
</script>

{#if preuve.en}
  <Modal title="Confirme que c’est bien toi" onclose={() => preuve.en?.(false)}>
    <div class="ad-porte"><Deverrouiller {nom} confirmation onouvert={() => preuve.en?.(true)} /></div>
  </Modal>
{/if}
