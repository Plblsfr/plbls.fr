<script lang="ts">
  import LogoChargement from './LogoChargement.svelte'

  let { size = 'md', label = 'Chargement', text = '' }: { size?: 'sm' | 'md' | 'lg'; label?: string; text?: string } = $props()
</script>

<span class="loader loader-{size}" role="status" aria-label={text || label}>
  <span class="logo"><LogoChargement /></span>
  {#if text}<span class="loader-text v-mute">{text}</span>{/if}
</span>

<style>
  .loader { display: inline-flex; flex-direction: column; align-items: center; gap: 8px; opacity: 0; animation: loader-in 0s linear 300ms forwards; }
  .logo { display: block; width: 40px; height: 40px; }
  .loader-sm .logo { width: 20px; height: 20px; }
  .loader-lg .logo { width: 96px; height: 96px; }
  @keyframes loader-in { to { opacity: 1; } }
</style>
