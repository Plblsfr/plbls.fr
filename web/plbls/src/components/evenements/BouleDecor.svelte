<script lang="ts">
  import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'

  let { class: classe = '' }: { class?: string } = $props()
  const allume = $derived(!evenements.eteint)
</script>

{#if evenements.actif}
  <button type="button" class="boule {classe}" aria-pressed={allume} aria-label="Décor « {evenements.actif.name} »" title={allume ? 'Éteindre le décor' : 'Allumer le décor'} onclick={() => evenements.basculer()}>
    <svg viewBox="0 0 40 48" aria-hidden="true" focusable="false">
      <rect x="16" y="2" width="8" height="7" rx="1.5" fill="#c9a24a" />
      <circle cx="20" cy="28" r="17" fill="currentColor" />
      <path d="M5 26c6 4 24 4 30 0M6 33c6 3 22 3 28 0" stroke="#fff" stroke-opacity=".7" stroke-width="2" fill="none" />
      <circle cx="14" cy="21" r="3.5" fill="#fff" fill-opacity=".55" />
    </svg>
  </button>
{/if}

<style>
  .boule { display: grid; place-items: center; width: 44px; height: 52px; padding: 4px; border: 0; border-radius: var(--r-s); background: transparent; color: var(--c-boule, #d8283f); cursor: pointer; transform-origin: 50% 0; transition: transform var(--d) var(--sortie), filter var(--d) var(--sortie); }
  .boule svg { width: 100%; height: 100%; }
  .boule:hover { transform: rotate(8deg); }
  .boule[aria-pressed='false'] { color: #8a8f99; filter: saturate(0); opacity: 0.7; }
  .boule:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
  @media (pointer: coarse) { .boule { min-width: 44px; min-height: 44px; } }
</style>
