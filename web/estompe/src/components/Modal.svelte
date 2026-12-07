<script lang="ts">
  import type { Snippet } from 'svelte'
  import { fermableParRetour } from '../lib/retour'

  let { title, wide = false, onclose, children }: { title: string; wide?: boolean; onclose: () => void; children: Snippet } = $props()
  $effect(() => fermableParRetour(() => onclose()))
</script>

<plbls-modal open {title} data-wide={wide || undefined} onplbls-close={onclose}>
  {@render children()}
</plbls-modal>
