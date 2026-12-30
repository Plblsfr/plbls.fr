<script lang="ts">
  import type { CleCategorie } from './api'
  import { arcs, couleur, RAYON, type Segment } from './calculs'

  let { segments, choisi = null, description, titre, montant }: {
    segments: Segment[]; choisi?: CleCategorie | null; description: string; titre: string; montant: string
  } = $props()

  const id = $props.id()
  const liste = $derived(arcs(segments))
</script>

<div class="tir-anneau">
  <svg viewBox="0 0 200 200" role="img" aria-label={description}>
    <defs>
      <pattern id="{id}-h" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <rect width="5" height="5" style:fill="var(--surface)"></rect>
        <rect width="2" height="5" style:fill="var(--rose-fonce)"></rect>
      </pattern>
    </defs>
    <circle cx="100" cy="100" r={RAYON} fill="none" style:stroke="var(--trait)" stroke-width="22" stroke-opacity={liste.length ? 0 : 1}></circle>
    <g transform="rotate(-90 100 100)">
      {#each liste as a (a.key)}
        {@const ici = choisi === a.key}
        <circle data-cle={a.key} cx="100" cy="100" r={RAYON} fill="none" stroke={a.key === 'a_confirmer' ? `url(#${id}-h)` : undefined} style:stroke={a.key === 'a_confirmer' ? undefined : couleur(a.key)}
          stroke-width={ici ? 30 : 22} stroke-opacity={choisi === null || ici ? 1 : 0.28} stroke-dasharray={a.dash} stroke-dashoffset={a.offset}></circle>
      {/each}
    </g>
  </svg>
  <span class="tir-centre">
    <span class="tir-centre-titre">{titre}</span>
    <span class="tir-centre-montant">{montant}</span>
  </span>
</div>
