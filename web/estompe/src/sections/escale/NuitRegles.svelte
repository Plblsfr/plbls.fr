<script lang="ts">
  import ChampDate from '../../components/ChampDate.svelte'
  import type { Etape, NuitCalculee, ReglesNuit } from './api'
  import { REGLES } from './etapes'
  import { raisonNuit } from './feuille'
  import { duree } from './formats'

  let { etape, calcul = null, perime = false, pose = false, desactive = false, onchanger, onpoint }: { etape: Etape; calcul?: NuitCalculee | null; perime?: boolean; pose?: boolean; desactive?: boolean; onchanger: (n: ReglesNuit) => void; onpoint: () => void } = $props()

  const n = $derived(etape.nuit)
  let rayon = $state(15)
  $effect(() => { rayon = n.rayon_km })

  type Cle = 'heure_limite' | 'conduite_max_min' | 'distance_max_km' | 'point'
  const regles = $derived<{ cle: Cle; label: string; actif: boolean; aide: string }[]>([
    { cle: 'heure_limite', label: n.heure_limite ?? REGLES.heure_limite, actif: !!n.heure_limite, aide: 'Heure limite d’arrivée' },
    { cle: 'conduite_max_min', label: duree((n.conduite_max_min ?? REGLES.conduite_max_min) * 60), actif: !!n.conduite_max_min, aide: 'Durée de conduite maximale du jour' },
    { cle: 'distance_max_km', label: `${n.distance_max_km ?? REGLES.distance_max_km} km`, actif: !!n.distance_max_km, aide: 'Distance maximale du jour' },
    { cle: 'point', label: 'Point', actif: !!n.point, aide: 'Point placé à la main sur la carte' },
  ])

  const aucune = $derived(!n.heure_limite && !n.conduite_max_min && !n.distance_max_km && !n.point)
  const raison = $derived(aucune ? '' : calcul && !perime ? raisonNuit(calcul.raison, etape) : '')

  function basculer(cle: Cle, actif: boolean) {
    if (cle === 'point') {
      if (actif) onchanger({ ...n, point: null })
      else onpoint()
      return
    }
    onchanger({ ...n, [cle]: actif ? null : REGLES[cle] })
  }

  const changer = (p: Partial<ReglesNuit>) => onchanger({ ...n, ...p })
  const entier = (v: string, min: number, max: number) => { const x = Math.round(Number(v)); return Number.isFinite(x) ? Math.min(max, Math.max(min, x)) : null }
</script>

<fieldset class="voy-regles" disabled={desactive}>
  <legend class="voy-lab">S’arrêter au premier atteint</legend>
  <div class="voy-segment voy-segment--4">
    {#each regles as r (r.cle)}
      <button type="button" aria-pressed={r.actif} title={r.aide} aria-label="{r.aide} : {r.label}" onclick={() => basculer(r.cle, r.actif)}>{r.label}</button>
    {/each}
  </div>
  <p class="voy-lab" aria-live="polite">
    {#if pose}Touchez la carte pour placer le point de la nuit.
    {:else if aucune}Aucune règle : placez un point ou choisissez une limite.
    {:else if raison}Arrêt fixé par <strong class="voy-rose">{raison}</strong>
    {:else}Le point sera placé au prochain calcul.{/if}
  </p>
  {#if n.heure_limite || n.conduite_max_min || n.distance_max_km}
    <div class="voy-regles-reglages">
      {#if n.heure_limite}<label class="voy-mini">Heure<ChampDate type="time" required value={n.heure_limite} onchange={(v) => v && changer({ heure_limite: v })} /></label>{/if}
      {#if n.conduite_max_min}<label class="voy-mini">Route (h)<input type="number" min="0.5" max="15" step="0.5" value={n.conduite_max_min / 60} onchange={(e) => { const h = Number(e.currentTarget.value); if (h >= 0.5 && h <= 15) changer({ conduite_max_min: Math.round(h * 60) }) }} /></label>{/if}
      {#if n.distance_max_km}<label class="voy-mini">Km<input type="number" min="10" max="2000" step="10" value={n.distance_max_km} onchange={(e) => { const d = entier(e.currentTarget.value, 10, 2000); if (d) changer({ distance_max_km: d }) }} /></label>{/if}
    </div>
  {/if}
  <label class="voy-rayon">Rayon<input type="range" min="1" max="50" bind:value={rayon} onchange={() => changer({ rayon_km: rayon })} /><strong>{rayon} km</strong></label>
  <label class="voy-mini">Reprise le lendemain<ChampDate type="time" required value={n.reprise} onchange={(v) => v && changer({ reprise: v })} /></label>
</fieldset>
