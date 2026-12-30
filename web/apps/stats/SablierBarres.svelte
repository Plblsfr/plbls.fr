<script lang="ts">
  import type { Barre } from './stats'

  let { liste, description }: { liste: Barre[]; description: string } = $props()
  let choisi = $state<number | null>(null)
  const borne = (i: number) => Math.max(0, Math.min(liste.length - 1, i))
  const depart = $derived(Math.max(0, liste.findLastIndex((b) => b.actif)))

  function viser(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    if (r.width) choisi = borne(Math.floor(((e.clientX - r.left) / r.width) * liste.length))
  }
  function touche(e: KeyboardEvent) {
    const pas = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
    if (!pas) return
    e.preventDefault()
    choisi = borne(choisi === null ? depart : choisi + pas)
  }
</script>

<div class="sab-col">
  <div class="sab-barres sab-barres--vives" class:sab-barres--serrees={liste.length > 7} role="slider" tabindex="0" aria-label={description} aria-valuemin={0} aria-valuemax={liste.length - 1} aria-valuenow={choisi ?? depart} aria-valuetext={liste[choisi ?? depart]?.texte} onpointerdown={viser} onpointermove={viser} onkeydown={touche}>
    {#each liste as b, i (b.jour)}<span class:choisi={i === choisi}><span><i class:off={!b.actif} style:height="{b.hauteur}%"></i></span><small>{b.repere}</small></span>{/each}
  </div>
  <p class="sab-note sab-barres-lu" aria-live="polite">{choisi === null ? 'Touche une barre pour voir sa durée.' : liste[choisi]?.texte}</p>
</div>
