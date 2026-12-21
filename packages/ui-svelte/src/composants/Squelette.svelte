<script lang="ts">
  let { forme = 'ligne', largeur, hauteur, nombre = 1, label, class: classe = '' }: { forme?: 'ligne' | 'bloc' | 'rond'; largeur?: string; hauteur?: string; nombre?: number; label?: string; class?: string } = $props()
</script>

<span class="squelette {classe}" role={label ? 'status' : undefined} aria-label={label} aria-hidden={label ? undefined : 'true'}>
  {#each { length: Math.max(1, nombre) }, i (i)}
    <span class="os os-{forme}" style:width={largeur} style:height={hauteur}></span>
  {/each}
</span>

<style>
  .squelette { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .os { display: block; width: 100%; background: linear-gradient(90deg, var(--papier-2) 30%, var(--papier-3) 50%, var(--papier-2) 70%); background-size: 300% 100%; animation: os-reflet 1.6s ease-in-out infinite; }
  .os-ligne { height: 0.9em; border-radius: var(--r-xs); }
  .os-ligne:last-child:not(:first-child) { width: 60%; }
  .squelette:has(.os-bloc) { height: 100%; }
  .os-bloc { height: 100%; min-height: 48px; border-radius: var(--r-s); }
  .os-rond { width: 40px; height: 40px; border-radius: var(--r-p); flex: none; }
  @keyframes os-reflet { from { background-position: 100% 0; } to { background-position: 0 0; } }
  @media (prefers-reduced-motion: reduce) { .os { animation: none; } }
  :global(:root[data-motion='reduit']) .os { animation: none; }
</style>
