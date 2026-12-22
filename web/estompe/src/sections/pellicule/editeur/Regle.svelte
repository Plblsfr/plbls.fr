<script lang="ts">
  let { valeur, min = -100, max = 100, pas = 1, label, nomme = false, unite = '', onregler, onvalider }: {
    valeur: number; min?: number; max?: number; pas?: number; label: string; nomme?: boolean; unite?: string; onregler: (v: number) => void; onvalider: () => void
  } = $props()

  const GRADUATIONS = 40
  let largeur = $state(1)
  let prise: { x: number; valeur: number; bouge: boolean } | null = null
  let dernierAppui = 0

  const texte = $derived(`${valeur > 0 && min < 0 ? '+' : valeur < 0 ? '−' : ''}${String(Math.abs(valeur)).replace('.', ',')}${unite}`)
  const borner = (v: number) => Math.min(max, Math.max(min, Math.round(v / pas) * pas))
  const poser = (v: number) => { onregler(+borner(v).toFixed(2)) }

  function saisir(e: PointerEvent & { currentTarget: HTMLElement }) {
    e.currentTarget.setPointerCapture(e.pointerId)
    prise = { x: e.clientX, valeur, bouge: false }
  }
  function bouger(e: PointerEvent) {
    if (!prise) return
    const dx = e.clientX - prise.x
    if (Math.abs(dx) > 3) prise.bouge = true
    if (!prise.bouge) return
    const v = prise.valeur + (dx / largeur) * (max - min)
    poser(min < 0 && Math.abs(v) < (max - min) * 0.01 ? 0 : v)
  }
  function lacher(e: PointerEvent) {
    if (!prise) return
    if (!prise.bouge) {
      if (e.timeStamp - dernierAppui < 400) poser(Math.max(0, min))
      dernierAppui = e.timeStamp
    }
    prise = null
    onvalider()
  }
  function touche(e: KeyboardEvent) {
    const d = { ArrowLeft: -pas, ArrowDown: -pas, ArrowRight: pas, ArrowUp: pas, PageDown: -10 * pas, PageUp: 10 * pas }[e.key]
    if (d) poser(valeur + d)
    else if (e.key === 'Home') poser(min)
    else if (e.key === 'End') poser(max)
    else return
    e.preventDefault()
    onvalider()
  }
</script>

<div class="pel-regle">
  <output class="pel-regle-valeur" aria-hidden="true">{#if nomme}<small>{label}</small>{/if}{texte}</output>
  <div class="pel-regle-piste" role="slider" tabindex="0" aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={valeur} aria-valuetext={texte}
    bind:clientWidth={largeur} onpointerdown={saisir} onpointermove={bouger} onpointerup={lacher} onpointercancel={lacher} onkeydown={touche}>
    {#each { length: GRADUATIONS + 1 }, i (i)}<span class="pel-regle-trait" class:pel-regle-fort={i % 5 === 0} style:left="{(i / GRADUATIONS) * 100}%"></span>{/each}
    <span class="pel-regle-index" style:left="{((valeur - min) / (max - min)) * 100}%"></span>
  </div>
  <p class="pel-regle-aide">Glisse la règle · double appui pour revenir à 0</p>
</div>
