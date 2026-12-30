<script lang="ts">
  import type { Snippet } from 'svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { cranSuivant } from './feuillebas'

  let { label, cran = $bindable(1), element = $bindable(), occupe, onrecadrer, children }: { label: string; cran?: number; element?: HTMLElement; occupe?: boolean; onrecadrer?: () => void; children: Snippet } = $props()

  let tirage = $state<number | null>(null)
  let glisse = false

  const hauteurs = () => { const h = element?.parentElement?.clientHeight ?? 0; return [168, Math.round(h * 0.52), h - 8] }

  function saisir(ev: PointerEvent) {
    const poignee = ev.currentTarget as HTMLElement
    const depart = ev.clientY
    const hauteur = element?.offsetHeight ?? 0
    const fin = new AbortController()
    glisse = false
    poignee.setPointerCapture?.(ev.pointerId)
    poignee.addEventListener('pointermove', (e) => {
      if (Math.abs(e.clientY - depart) > 6) glisse = true
      if (glisse) tirage = Math.max(120, Math.min(hauteurs()[2], hauteur + depart - e.clientY))
    }, { signal: fin.signal })
    const lacher = () => {
      fin.abort()
      if (tirage !== null) cran = cranSuivant(hauteurs(), cran, tirage)
      tirage = null
    }
    poignee.addEventListener('pointerup', lacher, { signal: fin.signal })
    poignee.addEventListener('pointercancel', lacher, { signal: fin.signal })
  }
  const toucher = () => { if (!glisse) cran = (cran + 1) % 3; glisse = false }
</script>

<section class="voy-panneau voy-surface" aria-label={label} aria-busy={occupe} bind:this={element} data-cran={cran} style:height={tirage === null ? undefined : `${tirage}px`} style:transition={tirage === null ? undefined : 'none'} ontransitionend={(e) => { if (e.target === element && e.propertyName === 'height' && cran < 2) onrecadrer?.() }} use:garderPlace>
  <button type="button" class="voy-poignee" aria-label="Agrandir ou réduire la feuille" onpointerdown={saisir} onclick={toucher}></button>
  {@render children()}
</section>
