<script lang="ts">
  import { THEMES, type Decor } from '../../../../socle/lib/evenement'
  import { evenements } from '../../../../apps/estompe/lib/evenement.svelte'

  let { decor: impose, nombre, fond = false }: { decor?: Decor | null; nombre?: number; fond?: boolean } = $props()

  const decor = $derived(impose === undefined ? evenements.decor : impose)
  const recette = $derived(decor ? THEMES[decor].particules : null)
  const liste = $derived(recette ? Array.from({ length: nombre ?? recette.nombre }, () => ({
    gauche: Math.random() * 100,
    taille: (recette.taille[0] + Math.random() * (recette.taille[1] - recette.taille[0])) * (fond ? 1.3 : 1),
    couleur: recette.couleurs[Math.floor(Math.random() * recette.couleurs.length)],
    derive: Math.round(Math.random() * 60 - 30),
    tour: Math.round(Math.random() * 360 - 180),
    duree: 16 + Math.random() * 12,
    delai: Math.random() * 28,
  })) : [])
</script>

{#if recette}
  <div class="particules" class:fond data-forme={recette.forme} aria-hidden="true">
    {#each liste as p, i (i)}
      <i style:left="{p.gauche}%" style:--taille="{p.taille}px" style:--derive="{p.derive}px" style:--tour="{p.tour}deg" style:color={p.couleur} style:animation-duration="{p.duree}s" style:animation-delay="-{p.delai}s">
        {#if recette.forme === 'coeur'}
          <svg viewBox="0 0 24 22" focusable="false"><path d="M12 21 2.5 11.5A5.5 5.5 0 0 1 12 4a5.5 5.5 0 0 1 9.5 7.5Z" fill="currentColor" /></svg>
        {:else if recette.forme === 'fleur'}
          <svg viewBox="0 0 20 20" focusable="false"><g fill="currentColor"><ellipse cx="10" cy="4.5" rx="3" ry="4.5" /><ellipse cx="10" cy="15.5" rx="3" ry="4.5" /><ellipse cx="4.5" cy="10" rx="4.5" ry="3" /><ellipse cx="15.5" cy="10" rx="4.5" ry="3" /></g><circle cx="10" cy="10" r="2.4" fill="#ffd166" /></svg>
        {:else if recette.forme === 'feuille'}
          <svg viewBox="0 0 24 24" focusable="false"><path d="M12 2c3 4 9 5 9 11-4-1-6 2-9 9-3-7-5-10-9-9 0-6 6-7 9-11Z" fill="currentColor" /></svg>
        {/if}
      </i>
    {/each}
  </div>
{/if}

<style>
  .particules { position: absolute; inset: 0; z-index: 4; overflow: hidden; pointer-events: none; contain: strict; }
  .particules.fond { z-index: auto; }
  .particules i { position: absolute; top: -100%; width: var(--taille); height: 100%; animation-name: tombe; animation-timing-function: linear; animation-iteration-count: infinite; will-change: transform; }
  .particules i > svg, [data-forme='rond'] i::after { position: absolute; bottom: 0; left: 0; width: var(--taille); height: var(--taille); }
  [data-forme='rond'] i::after { content: ''; border-radius: 50%; background: currentColor; }
  .particules i > svg { animation: tourne 9s ease-in-out infinite alternate; }
  @keyframes tombe { to { transform: translate3d(var(--derive), 100%, 0); } }
  @keyframes tourne { from { transform: rotate(calc(var(--tour) * -0.5)); } to { transform: rotate(var(--tour)); } }
  @media (prefers-reduced-motion: reduce) { .particules { display: none; } }
  :global(:root[data-motion='reduit']) .particules { display: none; }
</style>
