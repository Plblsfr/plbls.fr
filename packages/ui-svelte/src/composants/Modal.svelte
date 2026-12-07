<script lang="ts">
  import type { Snippet } from 'svelte'
  import { fermableParRetour } from '../lib/retour'

  let { title, wide = false, onclose, children, pied }: { title: string; wide?: boolean; onclose: () => void; children: Snippet; pied?: Snippet } = $props()
  $effect(() => fermableParRetour(() => onclose()))
</script>

<plbls-modal open {title} data-wide={wide || undefined} onplbls-close={onclose}>
  {@render children()}
  {#if pied}<div class="v-actions modal-pied">{@render pied()}</div>{/if}
</plbls-modal>

<style>
  .modal-pied { margin-top: 20px; }
</style>
