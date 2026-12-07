<script lang="ts">
  import type { Snippet } from 'svelte'

  let { title, wide = false, onclose, children, pied }: { title: string; wide?: boolean; onclose: () => void; children: Snippet; pied?: Snippet } = $props()
</script>

<plbls-modal open {title} data-wide={wide || undefined} onplbls-close={onclose}>
  {@render children()}
  {#if pied}<div class="modal-pied">{@render pied()}</div>{/if}
</plbls-modal>

<style>
  .modal-pied { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-top: 20px; }
</style>
