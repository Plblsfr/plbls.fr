<script lang="ts">
  import type { SerieCourbe } from '../lib/types'
  import { graduations, plusProche, trace } from '../lib/courbes'

  type Props = {
    label: string
    instants: number[]
    series: SerieCourbe[]
    debut: number
    fin: number
    ecart: number
    formater: (valeur: number) => string
    dater: (instant: number) => string
    daterAxe?: (instant: number) => string
    pasMin?: number
    class?: string
  }

  const HAUTEUR = 200
  const HAUT = 10
  const BAS = 26
  const GAUCHE = 64
  const DROITE = 12

  let { label, instants, series, debut, fin, ecart, formater, dater, daterAxe = dater, pasMin = 1, class: classe = '' }: Props = $props()
  let mesuree = $state(0)
  let vise = $state<number | null>(null)
  const largeur = $derived(mesuree || 600)
  const choisi = $derived(vise === null || !instants.length ? null : plusProche(instants, vise))
  const lu = $derived(choisi ?? instants.length - 1)
  const reperes = $derived(graduations(series.flatMap((s) => s.valeurs), pasMin))
  const bas = $derived(reperes[0])
  const haut = $derived(reperes[reperes.length - 1])
  const x = $derived((t: number) => GAUCHE + ((t - debut) / Math.max(1, fin - debut)) * (largeur - GAUCHE - DROITE))
  const y = $derived((v: number) => HAUTEUR - BAS - ((v - bas) / (haut - bas)) * (HAUTEUR - HAUT - BAS))
  const dates = $derived([0, 1, 2, 3].map((i) => debut + ((fin - debut) * i) / 3))
  const couleur = (i: number) => `var(--serie-${(i % 4) + 1})`
  const tirets = (i: number) => (i < 4 ? undefined : '6 4')
  const lecture = $derived(lu < 0 ? '' : `${dater(instants[lu])} : ${series.map((s) => `${s.nom} ${dire(s.valeurs[lu])}`).join(', ')}`)

  function dire(v: number | null | undefined) {
    return v == null ? 'illisible' : formater(v)
  }

  function viser(e: PointerEvent & { currentTarget: SVGSVGElement }) {
    const px = e.clientX - e.currentTarget.getBoundingClientRect().left
    vise = debut + ((px - GAUCHE) / (largeur - GAUCHE - DROITE)) * (fin - debut)
  }

  function touche(e: KeyboardEvent) {
    const dernier = instants.length - 1
    const cible = { ArrowLeft: lu - 1, ArrowDown: lu - 1, ArrowRight: lu + 1, ArrowUp: lu + 1, PageDown: lu - 12, PageUp: lu + 12, Home: 0, End: dernier }[e.key]
    if (cible === undefined) return
    e.preventDefault()
    vise = instants[Math.min(dernier, Math.max(0, cible))]
  }
</script>

<div class="courbes {classe}" bind:clientWidth={mesuree}>
  {#if instants.length}
    <div class="courbes-lu">
      <span class="courbes-date">{dater(instants[lu])}</span>
      {#each series as s, i (s.nom)}
        <span class="courbes-serie"><svg width="18" height="4" aria-hidden="true"><line x1="0" x2="18" y1="2" y2="2" stroke-width="3" stroke-dasharray={tirets(i)} style:stroke={couleur(i)}></line></svg>{s.nom} <b>{dire(s.valeurs[lu])}</b></span>
      {/each}
    </div>
    <div class="courbes-cadre" role="slider" tabindex="0" aria-label={label} aria-valuemin={0} aria-valuemax={instants.length - 1} aria-valuenow={lu} aria-valuetext={lecture} onkeydown={touche} onblur={() => (vise = null)}>
      <svg width={largeur} height={HAUTEUR} aria-hidden="true" onpointerdown={viser} onpointermove={viser} onpointerleave={() => (vise = null)}>
        {#each reperes as r (r)}
          <line class="courbes-grille" x1={GAUCHE} x2={largeur - DROITE} y1={y(r)} y2={y(r)}></line>
          <text x={GAUCHE - 8} y={y(r)} dy="0.35em" text-anchor="end">{formater(r)}</text>
        {/each}
        {#each dates as d, i (i)}
          <text x={x(d)} y={HAUTEUR - 6} text-anchor={i === 0 ? 'start' : i === 3 ? 'end' : 'middle'}>{daterAxe(d)}</text>
        {/each}
        {#each series as s, i (s.nom)}
          <path d={trace(instants, s.valeurs, ecart, x, y)} style:stroke={couleur(i)} stroke-dasharray={tirets(i)}></path>
        {/each}
        {#if choisi !== null}
          <line class="courbes-vise" x1={x(instants[choisi])} x2={x(instants[choisi])} y1={HAUT} y2={HAUTEUR - BAS}></line>
          {#each series as s, i (s.nom)}
            {@const v = s.valeurs[choisi]}
            {#if v != null}<circle cx={x(instants[choisi])} cy={y(v)} r="4.5" style:fill={couleur(i)}></circle>{/if}
          {/each}
        {/if}
      </svg>
    </div>
  {/if}
</div>

<style>
  .courbes { min-width: 0; }
  .courbes-lu { display: flex; flex-wrap: wrap; gap: 4px 16px; margin-bottom: 8px; font-size: 14px; }
  .courbes-date { color: var(--gris); }
  .courbes-serie { display: inline-flex; align-items: center; gap: 6px; }
  .courbes-serie b, .courbes-date { font-variant-numeric: tabular-nums; }
  .courbes-cadre { border-radius: var(--r-xs); outline: none; }
  .courbes-cadre:focus-visible { box-shadow: var(--anneau); }
  .courbes-cadre > svg { display: block; touch-action: pan-y; }
  text { fill: var(--gris); font-size: var(--t-min); font-variant-numeric: tabular-nums; }
  path { fill: none; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  circle { stroke: var(--surface); stroke-width: 2; }
  .courbes-grille { stroke: var(--trait); }
  .courbes-vise { stroke: var(--trait-fort); }
</style>
