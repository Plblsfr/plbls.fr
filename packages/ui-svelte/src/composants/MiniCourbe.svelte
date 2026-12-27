<script lang="ts">
  import { trace } from '../lib/courbes'

  type Props = {
    instants: number[]
    valeurs: (number | null)[]
    debut: number
    fin: number
    ecart: number
    seuil?: number
    etendueMin?: number
    class?: string
  }

  const LARGEUR = 300
  const HAUTEUR = 40
  const MARGE = 3

  let { instants, valeurs, debut, fin, ecart, seuil, etendueMin = 1, class: classe = '' }: Props = $props()
  const lues = $derived([...valeurs, seuil ?? null].filter((v) => v !== null))
  const min = $derived(lues.reduce((a, b) => Math.min(a, b), lues[0] ?? 0))
  const max = $derived(lues.reduce((a, b) => Math.max(a, b), lues[0] ?? 0))
  const etendue = $derived(Math.max(etendueMin, max - min))
  const x = $derived((t: number) => ((t - debut) / Math.max(1, fin - debut)) * LARGEUR)
  const y = $derived((v: number) => HAUTEUR / 2 - ((v - (min + max) / 2) / etendue) * (HAUTEUR - 2 * MARGE))
</script>

<svg class="mini-courbe {classe}" viewBox="0 0 {LARGEUR} {HAUTEUR}" preserveAspectRatio="none" aria-hidden="true">
  {#if seuil !== undefined}<line x1="0" x2={LARGEUR} y1={y(seuil)} y2={y(seuil)}></line>{/if}
  <path d={trace(instants, valeurs, ecart, x, y)}></path>
</svg>

<style>
  .mini-courbe { display: block; width: 100%; height: 40px; overflow: visible; }
  line { stroke: var(--gris); stroke-dasharray: 4 4; vector-effect: non-scaling-stroke; }
  path { fill: none; stroke: var(--serie-1); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; }
</style>
