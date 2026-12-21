<script lang="ts">
  import type { Mois } from './api'
  import { pellicule } from './pellicule.svelte'
  import { moisA, positionDe, reperes } from './vues'

  let { mois }: { mois: Mois[] } = $props()

  const annees = $derived(reperes(mois))
  const nomMois = new Intl.DateTimeFormat('fr-FR', { month: 'long', year: 'numeric' })
  const titre = (cle: string) => nomMois.format(new Date(Number(cle.slice(0, 4)), Number(cle.slice(5)) - 1, 1))

  let rail = $state<HTMLElement>()
  let hauteur = $state(0)
  let actuel = $state(0)
  let haut = $state(76)
  let survol = $state<number | null>(null)
  let occupe = $state(false)
  let glisse = false
  let bouge = false
  const MARGE = 12
  const place = (p: number) => `calc(${MARGE}px + ${p} * (100% - ${2 * MARGE}px))`

  const visibles = $derived.by(() => {
    let dernier = -Infinity
    return annees.map((a) => {
      const y = a.position * (hauteur - 2 * MARGE)
      const ok = y - dernier >= 18
      if (ok) dernier = y
      return { ...a, visible: ok }
    })
  })

  $effect(() => {
    const defile = rail?.closest('.pel')?.querySelector<HTMLElement>('.pel-defile')
    if (!defile) return
    haut = defile.offsetTop + 8
    const suivre = () => {
      const haut = defile.getBoundingClientRect().top
      const jour = [...defile.querySelectorAll<HTMLElement>('.pel-jour')].find((j) => j.getBoundingClientRect().bottom > haut + 8)
      if (jour?.dataset.cle) actuel = positionDe(jour.dataset.cle.slice(0, 7), mois)
    }
    suivre()
    defile.addEventListener('scroll', suivre, { passive: true })
    return () => defile.removeEventListener('scroll', suivre)
  })

  const fraction = (e: MouseEvent) => {
    const r = rail!.getBoundingClientRect()
    return Math.min(1, Math.max(0, (e.clientY - r.top - MARGE) / (r.height - 2 * MARGE)))
  }

  async function aller(p: number) {
    const cible = moisA(p, mois)
    if (!cible) return
    occupe = true
    actuel = positionDe(cible, mois)
    try {
      await pellicule.atteindre(cible)
      document.querySelector<HTMLElement>(`.pel-jour[data-cle^="${cible}"]`)?.scrollIntoView({ block: 'start' })
    } finally { occupe = false }
  }

  function appuyer(e: PointerEvent) {
    glisse = true
    bouge = false
    if (e.pointerType !== 'mouse') rail!.setPointerCapture(e.pointerId)
    survol = fraction(e)
  }
  const bouger = (e: PointerEvent) => { survol = fraction(e); if (glisse) bouge = true }
  function lacher(e: PointerEvent) {
    if (!glisse) return
    glisse = false
    if (!bouge && e.pointerType === 'mouse') return
    survol = null
    void aller(fraction(e))
  }
  function cliquer(e: MouseEvent) {
    if (bouge) { bouge = false; return }
    survol = null
    void aller(fraction(e))
  }
  const sortir = () => { if (!glisse) survol = null }

  function touche(e: KeyboardEvent) {
    const i = annees.findLastIndex((a) => a.position <= actuel + 1e-9)
    const j = e.key === 'ArrowDown' || e.key === 'PageDown' ? i + 1 : e.key === 'ArrowUp' || e.key === 'PageUp' ? i - 1 : e.key === 'Home' ? 0 : e.key === 'End' ? annees.length - 1 : -2
    if (j === -2) return
    e.preventDefault()
    const a = annees[Math.max(0, Math.min(annees.length - 1, j))]
    void aller(a.position)
  }
</script>

{#if annees.length > 1}
  <div
    class="pel-frise"
    class:occupe
    bind:this={rail}
    bind:clientHeight={hauteur}
    style:top="{haut}px"
    role="slider"
    tabindex="0"
    aria-label="Frise des années"
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={Math.round(actuel * 100)}
    aria-valuetext={titre(moisA(actuel, mois) ?? mois[0].month)}
    onpointerdown={appuyer}
    onpointermove={bouger}
    onpointerup={lacher}
    onclick={cliquer}
    onpointerleave={sortir}
    onkeydown={touche}
  >
    {#each visibles as a (a.annee)}
      <span class="pel-frise-annee" class:point={!a.visible} style:top={place(a.position)}>{a.visible ? a.annee : ''}</span>
    {/each}
    <span class="pel-frise-repere" style:top={place(actuel)} aria-hidden="true"></span>
    {#if survol !== null}<span class="pel-frise-bulle" style:top={place(survol)} aria-hidden="true">{titre(moisA(survol, mois) ?? '')}</span>{/if}
  </div>
{/if}
