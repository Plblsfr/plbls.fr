<script lang="ts">
  import type { Decor } from '../../../../socle/lib/evenement'
  import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'

  let { decor: impose }: { decor?: Decor | null } = $props()

  const decor = $derived(impose === undefined ? evenements.decor : impose)
</script>

{#if decor === 'noel'}
  <svg class="accessoire noel" viewBox="0 0 40 32" aria-hidden="true" focusable="false">
    <path d="M6 24C8 10 18 2 30 6c4 2 5 8 4 12L26 12C22 16 18 22 18 24Z" fill="#d6283b" />
    <rect x="3" y="22" width="22" height="7" rx="3.5" fill="#f4f6fb" />
    <circle cx="34" cy="20" r="4" fill="#f4f6fb" />
  </svg>
{:else if decor === 'valentin'}
  <svg class="accessoire valentin" viewBox="0 0 24 22" aria-hidden="true" focusable="false">
    <path d="M12 21 2.5 11.5A5.5 5.5 0 0 1 12 4a5.5 5.5 0 0 1 9.5 7.5Z" fill="#e8365d" stroke="#fff" stroke-width="1.5" />
  </svg>
{:else if decor === 'paques'}
  <svg class="accessoire paques" viewBox="0 0 40 30" aria-hidden="true" focusable="false">
    <path d="M10 28C6 18 6 4 11 2s6 14 4 26ZM26 28c-2-12 0-26 5-26s5 14 1 26Z" fill="#fff" stroke="#e7c9d4" stroke-width="1.5" />
    <path d="M11 24c-1-6-1-14 0-17M30 24c1-6 1-14 0-17" stroke="#f3b7c9" stroke-width="3" stroke-linecap="round" />
  </svg>
{:else if decor === 'halloween'}
  <svg class="accessoire halloween" viewBox="0 0 44 34" aria-hidden="true" focusable="false">
    <path d="M2 30c10-3 30-3 40 0-6 3-34 3-40 0Z" fill="#2a1840" />
    <path d="M12 29C16 20 20 8 30 2c-2 8-2 18 2 27Z" fill="#3a2156" />
    <rect x="13" y="24" width="18" height="4" rx="1" fill="#ff8a1f" />
  </svg>
{/if}

<style>
  .accessoire { position: absolute; pointer-events: none; overflow: visible; }
  .noel { top: -0.54em; left: -0.36em; width: 1.07em; transform: rotate(-14deg); }
  .valentin { top: -0.32em; right: -0.32em; width: 0.64em; transform: rotate(12deg); }
  .paques { top: -0.7em; left: 0.07em; width: 1.21em; }
  .halloween { top: -0.6em; left: -0.21em; width: 1.43em; transform: rotate(-10deg); }
</style>
