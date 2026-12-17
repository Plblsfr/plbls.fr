<script lang="ts">
  import { traceIcone } from './Icon.svelte'
</script>

<svg class="logo" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
  <g class="loup">{@html traceIcone('plbls')}</g>
</svg>

<style>
  .logo { display: block; width: 100%; height: 100%; overflow: visible; }
  .logo :global([fill='#3a3550']) { fill: var(--logo-corps, var(--logo-encre, #3a3550)); }
  .logo :global([stroke='#3a3550']:not([fill='none'])) { stroke: var(--logo-corps, var(--logo-encre, #3a3550)); }
  .loup { transform-origin: 12px 22px; animation: logo-souffle 1.6s ease-in-out infinite; }
  .loup :global(circle) { transform-box: fill-box; transform-origin: center; animation: logo-cligne 3.2s ease-in-out infinite; }
  @keyframes logo-souffle {
    0%, 100% { transform: translateY(0) rotate(-3deg); }
    50% { transform: translateY(-1.2px) rotate(3deg); }
  }
  @keyframes logo-cligne { 0%, 90%, 100% { transform: scaleY(1); } 95% { transform: scaleY(.1); } }
  @keyframes logo-fondu { 0%, 100% { opacity: 1; } 50% { opacity: .55; } }
  @media (prefers-reduced-motion: reduce) {
    .loup { animation: logo-fondu 2.4s ease-in-out infinite; }
    .loup :global(circle) { animation: none; }
  }
</style>
