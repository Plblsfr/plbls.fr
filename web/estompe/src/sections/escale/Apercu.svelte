<script lang="ts">
  import type { Position } from './api'
  import { cheminSvg, decoderPolyline6, projeterSvg, simplifier } from './polyline'

  let { trace = '', points = [], label, largeur = 480, hauteur = 270, entier = false }: { trace?: string; points?: (Position & { genre: 'depart' | 'nuit' | 'arrivee' | 'arret' })[]; label: string; largeur?: number; hauteur?: number; entier?: boolean } = $props()

  const dessin = $derived.by(() => {
    const ligne = simplifier(decoderPolyline6(trace), 0.002)
    const tous = projeterSvg([...ligne, ...points], { largeur, hauteur, marge: 28 })
    return { chemin: cheminSvg(tous.slice(0, ligne.length)), points: tous.slice(ligne.length).map((p, i) => ({ ...p, genre: points[i].genre })) }
  })
</script>

<svg class="voy-apercu" viewBox="0 0 {largeur} {hauteur}" preserveAspectRatio="xMidYMid {entier ? 'meet' : 'slice'}" role="img" aria-label={label}>
  <rect width={largeur} height={hauteur} class="voy-apercu-fond" />
  {#if dessin.chemin}
    <path d={dessin.chemin} class="voy-apercu-bord" />
    <path d={dessin.chemin} class="voy-apercu-trace" />
  {/if}
  {#each dessin.points as p, i (i)}
    <circle cx={p.x} cy={p.y} r={p.genre === 'nuit' ? 9 : p.genre === 'arret' ? 6 : 8} class="voy-apercu-point voy-apercu-point--{p.genre}" />
  {/each}
</svg>
