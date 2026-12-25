<script lang="ts">
  import type { Snippet } from 'svelte'

  let { active = true, message = '', children }: { active?: boolean; message?: string; children: Snippet } = $props()
</script>

<div class="v-barre" class:active>
  <p class="v-barre-message" aria-live="polite">{message}</p>
  <div class="v-barre-boutons">{@render children()}</div>
</div>
