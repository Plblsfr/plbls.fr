<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import { feu, type Couleur, type Feu, type Pinceau } from './feu'
  import { LIEUX, type CleLieu } from './lieux'
  import { figureDe, type Ecran } from './recap'

  let { ecrans, i, actif = $bindable(false) }: { ecrans: Ecran[]; i: number; actif?: boolean } = $props()

  const ATTENTE_POLICE_MS = 2500
  const COULEURS: Record<CleLieu, Couleur> = { ouverture: 'or', usage: 'glace', mois: 'violet', entracte: 'corail', heures: 'or', cinema: 'rose', messaging: 'glace', vocal: 'violet', emoji: 'or', virage: 'menthe', route: 'corail', trophees: 'or', serie: 'rose', voeux: 'or' }
  const TEINTES_LOUP: Record<string, string> = { '#3a3550': '#806bff', '#fde8ef': '#ffb8d6', '#101010': '#7a5626', '#ffffff': '#ffffff' }
  const FETE = { calme: 0.5, grande: 0.95 }

  let toile = $state<HTMLCanvasElement>()
  let modele = $state<HTMLElement>()
  let moteur = $state.raw<Feu | null>(null)
  let precedent = -1

  const police = () => getComputedStyle(document.documentElement).getPropertyValue('--f-titre').trim() || 'sans-serif'
  const emoji = (signe: string): Pinceau => (c, l, h) => {
    c.textAlign = 'center'
    c.textBaseline = 'middle'
    c.font = `400px ${police()}`
    c.fillText(signe, l / 2, h / 2 + 20)
    return [420, 420]
  }
  const loup: Pinceau = (c, l, h) => {
    c.setTransform(1.95, 0, 0, 1.95, l / 2 - 250, h / 2 - 250)
    for (const e of modele?.querySelectorAll('path, circle') ?? []) {
      const n = (a: string) => Number(e.getAttribute(a))
      const p = e.tagName === 'circle' ? new Path2D() : new Path2D(e.getAttribute('d') ?? '')
      if (e.tagName === 'circle') p.arc(n('cx'), n('cy'), n('r'), 0, Math.PI * 2)
      const teinte = TEINTES_LOUP[e.getAttribute('fill') ?? '']
      if (teinte) { c.fillStyle = teinte; c.fill(p) }
    }
    return [430, 440]
  }

  function jouer(f: Feu, rang: number) {
    const e = ecrans[rang]
    if (!e || rang === precedent) return
    f.scene({
      figure: e.cle === 'emoji' ? emoji(e.grand[0].texte) : figureDe(e).figure,
      couleur: COULEURS[e.cle],
      lieu: LIEUX[e.cle],
      sens: rang < precedent ? -1 : 1,
      fete: e.cle === 'ouverture' || e.cle === 'voeux' ? FETE.grande : FETE.calme,
      puis: e.cle === 'voeux' ? loup : null,
    })
    precedent = rang
  }

  onMount(() => {
    if (!toile) return
    const surface = toile
    const reduit = document.documentElement.dataset.motion === 'reduit' || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches)
    let f: Feu | null = null
    let fini = false
    const abandonner = () => { f = null; moteur = null; actif = false }
    try { f = feu(surface, { police: police(), reduit }) } catch { f = null }
    if (!f) return
    actif = true
    surface.addEventListener('webglcontextlost', abandonner)
    const observateur = new ResizeObserver(() => f?.refaire())
    observateur.observe(surface)
    const polices = Promise.all([document.fonts.load(`800 100px ${police()}`, '2026'), ...ecrans.filter((e) => e.cle === 'emoji').map((e) => document.fonts.load(`100px ${police()}`, e.grand[0].texte))])
    void Promise.race([polices.catch(() => null), new Promise((r) => setTimeout(r, ATTENTE_POLICE_MS))]).then(() => {
      if (fini || !f) return
      moteur = f
      f.lancer()
    })
    return () => {
      fini = true
      surface.removeEventListener('webglcontextlost', abandonner)
      observateur.disconnect()
      f?.arreter()
    }
  })
  $effect(() => {
    const [f, rang] = [moteur, i]
    if (f) untrack(() => jouer(f, rang))
  })
</script>

<svelte:window onpointermove={(e) => moteur?.pencher((e.clientX / innerWidth) * 2 - 1, 1 - (e.clientY / innerHeight) * 2)} />

{#snippet silhouettes()}
  {#each ['translate(6 10)', 'translate(88 34) scale(.7)'] as place, n (place)}
    <g transform={place}><path class="loup" style:--n={n} d="M42 80C70 86 86 66 78 42C74 52 66 50 60 58C54 64 50 68 42 68ZM30 26C14 34 8 60 9 84H51C52 60 46 34 30 26ZM8-8 25 5H35L52-8 53 14 62 25 50 28 45 36 30 46 15 36 10 28-2 25 7 14Z" /></g>
  {/each}
{/snippet}

<div class="feu" class:actif aria-hidden="true">
  <canvas bind:this={toile}></canvas>
  <span class="modele" bind:this={modele}><Icon name="plbls" /></span>
  {#key i}
    <svg class="loups" viewBox="0 0 150 92"><g class="lisere">{@render silhouettes()}</g>{@render silhouettes()}<path d="M-900 88H900V140H-900Z" /></svg>
  {/key}
</div>

<style>
  :global(.sab-story[data-theme-recap='feu']) { --papier: #0a0a22; --surface: #fff6ee; --encre: #fff6ee; --gris: #ece2f2; --rose: #a3335f; --trait-fort: rgb(255 246 238 / 32%); isolation: isolate; color-scheme: dark; }
  :global(.sab-story[data-theme-recap='feu'] .plbls-button) { border-color: transparent; background: #fff6ee; color: #2a1540; }
  :global(.sab-story[data-theme-recap='feu'] .plbls-button--contour) { background: #2a1540; color: #fff6ee; }
  :global(.sab-story[data-theme-recap='feu'] .sab-med) { background: #ffcf6e; color: #2a1540; }

  .feu { position: absolute; inset: 0; z-index: -1; overflow: hidden; pointer-events: none; background: linear-gradient(#0a0b26, #4a1c4e 80%, #17102f 83%); }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; transition: opacity 0.6s; }
  .actif canvas { opacity: 1; }
  .modele { display: none; }
  .loups { position: absolute; right: 7%; bottom: 0; width: min(30cqw, 200px, 26vh); max-width: none; overflow: visible; fill: #07040f; }
  .lisere { stroke: #d9a8cf; stroke-width: 2.4; }
  .loup { transform-box: fill-box; transform-origin: 50% 100%; animation: trotte 0.4s calc(var(--n) * 0.09s) ease-in-out 4 both; }
  @keyframes trotte { 50% { transform: translateY(-7px) rotate(3deg); } }

  :global(.sab-story[data-theme-recap='feu'] .sab-story-corps) { text-align: center; text-shadow: 0 0 20px #0a0a22, 0 0 6px #0a0a22, 0 1px 3px #0a0a22; }
  :global(.sab-story[data-theme-recap='feu'] .sab-story-corps > .sab-ligne) { justify-content: center; text-shadow: none; }
  :global(.sab-story[data-theme-recap='feu'] .sab-story-corps .sab-gagne) { text-shadow: 0 0 6px #0a0a22, 0 1px 3px #0a0a22; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps) { justify-content: flex-start; gap: clamp(6px, 1.5vh, 16px); padding-top: 35vh; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > :first-child) { position: absolute; top: 13%; left: 20px; right: 20px; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-xl) { font-size: clamp(30px, min(10.5cqw, 6.4vh), 84px); line-height: 1; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-t) { font-size: clamp(19px, min(5.8cqw, 3.4vh), 38px); }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-p) { font-size: clamp(14px, min(4cqw, 2.1vh), 20px); }
  :global(.sab-story[data-theme-recap='feu'] .sab-hl) { padding: 0; margin: 0; background: none; color: #ffd27a; }
  :global(.sab-story[data-theme-recap='feu'] .sab-etiquette) { border-color: transparent; background: #2a1540; color: #fff6ee; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > *) { animation: feu-monte 0.8s 1.7s cubic-bezier(0.16, 1, 0.3, 1) both; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > :first-child) { animation-delay: 0.5s; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > :nth-child(3)) { animation-delay: 1.85s; }
  :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > :nth-child(n + 4)) { animation-delay: 2s; }
  @keyframes -global-feu-monte { from { opacity: 0; transform: translateY(24px); } to { opacity: 1; transform: none; } }

  @media (max-height: 640px) {
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > ul) { zoom: 0.76; }
    :global(.sab-story[data-theme-recap='feu'] .sab-story-place) { padding: 4px 12px; font-size: 13px; }
  }
  @media (min-aspect-ratio: 105/100) {
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps) { max-width: none; justify-content: center; padding: 0 54cqw 14vh 4cqw; text-align: left; }
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > :first-child) { position: static; }
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > .sab-ligne) { justify-content: flex-start; }
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-xl) { font-size: clamp(30px, min(6cqw, 12vh), 96px); }
    :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-t) { font-size: clamp(18px, min(2.6cqw, 6vh), 38px); }
  }
  @media (prefers-reduced-motion: reduce) {
    .loup, :global(.sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > *) { animation: none; }
    canvas { transition: none; }
  }
  :global(:root[data-motion='reduit']) .loup, :global(:root[data-motion='reduit'] .sab-story[data-theme-recap='feu']:has(.actif) .sab-story-corps > *) { animation: none; }
  :global(:root[data-motion='reduit']) canvas { transition: none; }
</style>
