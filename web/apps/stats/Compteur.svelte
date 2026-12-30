<script lang="ts">
  let { texte }: { texte: string } = $props()
  const signes = $derived([...texte].map((c) => ({ c, chiffre: /\d/.test(c) ? Number(c) : null })))
  const chiffres = $derived(signes.filter((s) => s.chiffre !== null).length)
</script>

{#if chiffres}
  <span class="lu">{texte}</span><span class="vu" aria-hidden="true">{#each signes as s, n (n)}{#if s.chiffre === null}{s.c}{:else}<span class="rouleau"><span class="fixe">{s.c}</span><span class="bande" style:--n={n} style:--de={10 + s.chiffre}>{#each { length: 11 + s.chiffre } as _, k (k)}<i>{k % 10}</i>{/each}</span></span>{/if}{/each}</span>
{:else}{texte}{/if}

<style>
  .lu { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .rouleau { position: relative; display: inline-block; height: 1em; line-height: 1; vertical-align: baseline; clip-path: inset(0 -0.08em); font-variant-numeric: tabular-nums; }
  .fixe { visibility: hidden; }
  .bande { position: absolute; top: 0; left: 0; transform: translateY(calc(var(--de) * -1em)); animation: roule calc(1.1s + var(--n) * 130ms) 0.5s cubic-bezier(0.16, 1, 0.3, 1) both; }
  .bande i { display: block; height: 1em; font-style: normal; }
  @keyframes roule { from { transform: none; } }
  @media (prefers-reduced-motion: reduce) { .bande { animation: none; } }
  :global(:root[data-motion='reduit']) .bande { animation: none; }
</style>
