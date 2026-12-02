<script lang="ts" module>
  export interface SerieCourbe { id: string; nom: string; points: { t: number; v: number; max?: number }[]; couleur: string; pointille?: boolean }
  export interface Repere { valeur: number; nom: string; tone?: 'att' | 'dgr' | '' }
</script>

<script lang="ts">
  import { abscisse, echelle, etiquetteTemps, graduationsTemps, ordonnee, plusProche, trace, type Cadre } from './surveillance'

  let { titre, series, debut, fin, pas, format, max: maxFixe, reperes = [], hauteur = 180, mini = false }: {
    titre: string; series: SerieCourbe[]; debut: number; fin: number; pas: number; format: (v: number) => string; max?: number; reperes?: Repere[]; hauteur?: number; mini?: boolean
  } = $props()

  let largeur = $state(0)
  let curseur = $state<number | null>(null)
  const gauche = $derived(mini ? 0 : 56)
  const bas = $derived(mini ? 2 : 22)
  const haut = $derived(mini ? 2 : 8)
  const plafond = $derived(Math.max(...series.flatMap((s) => s.points.map((p) => Math.max(p.v, p.max ?? 0))), ...reperes.map((r) => r.valeur), 0))
  const ech = $derived(maxFixe !== undefined ? { max: maxFixe, valeurs: echelle(maxFixe).valeurs.filter((v) => v <= maxFixe) } : echelle(plafond * 1.05))
  const cadre = $derived<Cadre>({ debut, fin, max: ech.max, largeur: Math.max(largeur - gauche - (mini ? 0 : 8), 10), hauteur: Math.max(hauteur - bas - haut, 10), pas })
  const temps = $derived(mini ? [] : graduationsTemps(debut, fin, largeur < 420 ? 2 : 4))
  const vide = $derived(series.every((s) => !s.points.length))
  const reference = $derived(series.find((s) => s.points.length)?.points ?? [])
  const pointe = $derived(curseur === null ? null : plusProche(reference, curseur))
  const valeursPointe = $derived(pointe ? series.map((s) => ({ s, p: s.points.find((p) => p.t === pointe.t) ?? null })) : [])
  const xPointe = $derived(pointe ? gauche + abscisse(pointe.t, cadre) : 0)

  function survol(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect()
    const x = e.clientX - r.left - gauche
    curseur = debut + (Math.min(Math.max(x, 0), cadre.largeur) / cadre.largeur) * (fin - debut)
  }

  function clavier(e: KeyboardEvent) {
    if (!reference.length) return
    const i = pointe ? reference.indexOf(pointe) : reference.length - 1
    if (e.key === 'ArrowLeft') curseur = reference[Math.max(i - 1, 0)].t
    else if (e.key === 'ArrowRight') curseur = reference[Math.min(i + 1, reference.length - 1)].t
    else if (e.key === 'Escape') curseur = null
    else return
    e.preventDefault()
  }
</script>

<div class="qc" class:qc--mini={mini} bind:clientWidth={largeur} style:height="{hauteur}px">
  {#if largeur > 0}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <svg width={largeur} height={hauteur} role="img" aria-label={titre} tabindex={mini ? undefined : 0}
      onpointermove={survol} onpointerleave={() => (curseur = null)} onkeydown={clavier} onblur={() => (curseur = null)}>
      <g transform="translate({gauche},{haut})">
        {#if !mini}
          {#each ech.valeurs as v (v)}
            <line class="qc-grille" x1="0" x2={cadre.largeur} y1={ordonnee(v, cadre)} y2={ordonnee(v, cadre)}></line>
            <text class="qc-axe" x="-8" y={ordonnee(v, cadre)} text-anchor="end" dominant-baseline="middle">{format(v)}</text>
          {/each}
          {#each temps as t, i (t)}
            <text class="qc-axe" x={abscisse(t, cadre)} y={cadre.hauteur + 16} text-anchor={i === 0 ? 'start' : i === temps.length - 1 ? 'end' : 'middle'}>{etiquetteTemps(t, fin - debut)}</text>
          {/each}
        {/if}
        {#each reperes as r (r.nom)}
          <line class="qc-repere qc-repere--{r.tone ?? ''}" x1="0" x2={cadre.largeur} y1={ordonnee(r.valeur, cadre)} y2={ordonnee(r.valeur, cadre)}></line>
          {#if !mini}<text class="qc-axe qc-repere-nom" x={cadre.largeur - 4} y={ordonnee(r.valeur, cadre) - 5} text-anchor="end">{r.nom}</text>{/if}
        {/each}
        {#each series as s (s.id)}
          <path class="qc-ligne" d={trace(s.points, cadre)} style:stroke={s.couleur} stroke-dasharray={s.pointille ? '5 4' : undefined}></path>
        {/each}
        {#if pointe}
          <line class="qc-curseur" x1={abscisse(pointe.t, cadre)} x2={abscisse(pointe.t, cadre)} y1="0" y2={cadre.hauteur}></line>
          {#each valeursPointe as { s, p } (s.id)}
            {#if p}<circle class="qc-point" cx={abscisse(p.t, cadre)} cy={ordonnee(p.v, cadre)} r="4" style:fill={s.couleur}></circle>{/if}
          {/each}
        {/if}
      </g>
    </svg>
    {#if vide && !mini}<p class="qc-vide">Aucune donnée sur la période.</p>{/if}
    {#if pointe}
      <div class="qc-bulle" class:qc-bulle--gauche={xPointe > largeur / 2} class:qc-bulle--mini={mini} style:left={mini ? undefined : `${xPointe}px`} role="status">
        <strong>{new Date(pointe.t * 1000).toLocaleString('fr-FR', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</strong>
        {#each valeursPointe as { s, p } (s.id)}
          <span class="qc-bulle-ligne"><span class="qc-pastille" class:qc-pastille--pointille={s.pointille} style:background={s.couleur} aria-hidden="true"></span>{s.nom} : {p ? format(p.v) : '—'}{p?.max !== undefined && p.max > p.v * 1.05 ? ` (max ${format(p.max)})` : ''}</span>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .qc { position: relative; width: 100%; min-width: 0; }
  .qc svg { display: block; overflow: visible; touch-action: pan-y; }
  .qc svg:focus-visible { outline: none; box-shadow: var(--anneau); border-radius: var(--r-xs); }
  .qc-grille { stroke: var(--trait); stroke-width: 1; }
  .qc-axe { fill: var(--gris); font-size: 11px; font-family: var(--f-texte); font-variant-numeric: tabular-nums; }
  .qc-ligne { fill: none; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .qc--mini .qc-ligne { stroke-width: 1.75; }
  .qc-repere { stroke: var(--gris-2); stroke-width: 1; stroke-dasharray: 3 3; }
  .qc-repere--att { stroke: var(--attention); }
  .qc-repere--dgr { stroke: var(--danger); }
  .qc-repere-nom { font-size: 10.5px; }
  .qc-curseur { stroke: var(--encre-2); stroke-width: 1; opacity: 0.5; }
  .qc-point { stroke: var(--surface); stroke-width: 2; }
  .qc-vide { position: absolute; inset: 0; display: grid; place-items: center; margin: 0; color: var(--gris); font-size: 13px; pointer-events: none; }
  .qc-bulle { position: absolute; top: 0; z-index: 2; display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; border-radius: var(--r-s); background: var(--surface); box-shadow: var(--o2); color: var(--encre); font-size: 12px; white-space: nowrap; pointer-events: none; transform: translateX(10px); }
  .qc-bulle--gauche { transform: translateX(calc(-100% - 10px)); }
  .qc-bulle--mini { top: calc(100% + 6px); left: 0; transform: none; }
  .qc-bulle--mini.qc-bulle--gauche { left: auto; right: 0; }
  .qc-bulle-ligne { display: flex; gap: 6px; align-items: center; font-variant-numeric: tabular-nums; }
  .qc-pastille { flex: none; width: 10px; height: 3px; border-radius: 2px; }
  .qc-pastille--pointille { background-image: linear-gradient(90deg, transparent 50%, var(--surface) 50%) !important; background-size: 5px 3px; }
</style>
