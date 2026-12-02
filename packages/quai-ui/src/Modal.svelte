<script lang="ts">
  import type { Snippet } from 'svelte'
  import { hote } from './hote'

  let { title, wide = false, onclose, children }: { title: string; wide?: boolean; onclose: () => void; children: Snippet } = $props()
  const Fenetre = hote().composants.Fenetre
</script>

<Fenetre {title} {wide} {onclose} {children} />
