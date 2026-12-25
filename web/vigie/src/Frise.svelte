<script lang="ts">
  import { disponibilite, type Jour } from './lib'

  let { nom, jours }: { nom: string; jours: Jour[] } = $props()

  let choisi = $state<number | null>(null)
  const courant = $derived(choisi ?? jours.length - 1)

  function detail(j: Jour) {
    const date = new Date(`${j.date}T12:00:00Z`).toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
    if (!j.total) return `${date} : aucune mesure`
    return `${date} : ${disponibilite([j])}${j.latency_ms === null ? '' : `, ${j.latency_ms} ms en moyenne`}`
  }

  const fond = (j: Jour) => {
    if (!j.total) return 'var(--papier-3)'
    if (j.ok === j.total) return 'var(--ok)'
    const panne = Math.max(20, Math.round((1 - j.ok / j.total) * 100))
    return `linear-gradient(to top, var(--danger) ${panne}%, color-mix(in srgb, var(--ok) 35%, var(--surface)) ${panne}%)`
  }

  function pointer(e: PointerEvent & { currentTarget: HTMLElement }) {
    const r = e.currentTarget.getBoundingClientRect()
    choisi = Math.min(jours.length - 1, Math.max(0, Math.floor(((e.clientX - r.left) / r.width) * jours.length)))
  }

  function touche(e: KeyboardEvent) {
    const cible = { ArrowLeft: courant - 1, ArrowDown: courant - 1, ArrowRight: courant + 1, ArrowUp: courant + 1, Home: 0, End: jours.length - 1 }[e.key]
    if (cible === undefined) return
    e.preventDefault()
    choisi = Math.min(jours.length - 1, Math.max(0, cible))
  }
</script>

<div
  class="frise"
  role="slider"
  tabindex="0"
  aria-label="Disponibilité de {nom} jour par jour"
  aria-valuemin={1}
  aria-valuemax={jours.length}
  aria-valuenow={courant + 1}
  aria-valuetext={detail(jours[courant])}
  onpointermove={pointer}
  onpointerdown={pointer}
  onpointerleave={(e) => { if (e.pointerType === 'mouse') choisi = null }}
  onkeydown={touche}
  onblur={() => (choisi = null)}
>
  {#each jours as j, i (j.date)}<i class:choisi={i === choisi} style:background={fond(j)}></i>{/each}
</div>
<p class="legende" aria-hidden="true">
  {#if choisi === null}<span>Il y a {jours.length} jours</span><span>Aujourd’hui</span>{:else}<span>{detail(jours[choisi])}</span>{/if}
</p>

<style>
  .frise { display: flex; gap: clamp(1px, 0.25vw, 2px); height: 32px; border-radius: 4px; cursor: crosshair; touch-action: pan-y; }
  .frise:focus-visible { outline: var(--focus); outline-offset: 4px; }
  i { flex: 1 1 0; min-width: 0; border-radius: 2px; }
  .choisi { outline: 2px solid var(--encre); }
  .legende { display: flex; justify-content: space-between; margin: 6px 0 0; color: var(--gris); font-size: 14px; }
</style>
