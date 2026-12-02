<script lang="ts">
  let { size = 'md', label = 'Chargement', text = '' }: { size?: 'sm' | 'md' | 'lg'; label?: string; text?: string } = $props()
</script>

<span class="loader loader-{size}" role="status" aria-label={text || label}>
  <img src="/chargement.svg" alt="" aria-hidden="true" draggable="false" />
  {#if text}<span class="loader-text muted">{text}</span>{/if}
</span>

<style>
  .loader { display: inline-flex; flex-direction: column; align-items: center; gap: 8px; opacity: 0; animation: loader-in 0s linear 300ms forwards; }
  img { display: block; width: 40px; height: 40px; user-select: none; }
  .loader-sm img { width: 20px; height: 20px; }
  .loader-lg img { width: 96px; height: 96px; }
  @keyframes loader-in { to { opacity: 1; } }
</style>
