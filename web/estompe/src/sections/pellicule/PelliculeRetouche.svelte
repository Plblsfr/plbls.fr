<script lang="ts">
  import { Bouton, BoutonIcone, Loader, Segments, fermableParRetour, pieger } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { notify } from '../../lib/ui'
  import { source, type Media } from './api'
  import { pellicule } from './pellicule.svelte'
  import { CADRE_PLEIN, FILTRES, charger, dessiner, filtreCss, nettoyer, tournerCadre, type Cadre, type FiltreRetouche } from './retouche'

  let { media, onclose }: { media: Media; onclose: () => void } = $props()

  type Onglet = 'recadrer' | 'reglages' | 'filtres'
  type Prise = { mode: 'move' | 'nw' | 'ne' | 'sw' | 'se'; x: number; y: number; depart: Cadre }
  const MIN = 0.05
  const PRISES = ['nw', 'ne', 'sw', 'se'] as const

  let onglet = $state<Onglet>('reglages')
  const depart = untrack(() => ({ rotation: media.rotation as number, ...media.edits }))
  let rotation = $state(depart.rotation)
  let cadre = $state<Cadre>(depart.crop ?? CADRE_PLEIN)
  let brightness = $state(depart.brightness ?? 0)
  let contrast = $state(depart.contrast ?? 0)
  let saturation = $state(depart.saturation ?? 0)
  let filtre = $state<FiltreRetouche | ''>(depart.filter ?? '')
  let img = $state<HTMLImageElement>()
  let toile = $state<HTMLCanvasElement>()
  let zone = $state<HTMLElement>()
  let enregistrement = $state(false)
  let prise: Prise | null = null

  const retouche = $derived(nettoyer({ crop: cadre, brightness, contrast, saturation, filter: filtre || undefined }))
  const reglages = [
    { label: 'Luminosité', get: () => brightness, set: (v: number) => (brightness = v) },
    { label: 'Contraste', get: () => contrast, set: (v: number) => (contrast = v) },
    { label: 'Saturation', get: () => saturation, set: (v: number) => (saturation = v) },
  ]

  $effect(() => fermableParRetour(onclose))

  $effect(() => {
    let fini = false
    source(media.id, media.preview ? 'preview' : 'thumbnail').then(charger).then((i) => { if (!fini) img = i }, (e) => { notify.error(e, 'Image illisible.'); onclose() })
    return () => { fini = true }
  })

  $effect(() => { if (img && toile) dessiner(toile, img, rotation, onglet === 'recadrer' ? CADRE_PLEIN : cadre) })

  const borne = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v))

  function saisir(e: PointerEvent, mode: Prise['mode']) {
    e.stopPropagation()
    prise = { mode, x: e.clientX, y: e.clientY, depart: [...cadre] }
    zone?.setPointerCapture(e.pointerId)
  }

  function bouger(e: PointerEvent) {
    if (!prise || !zone) return
    const b = zone.getBoundingClientRect()
    const dx = (e.clientX - prise.x) / b.width
    const dy = (e.clientY - prise.y) / b.height
    let [x, y, l, h] = prise.depart
    if (prise.mode === 'move') { x = borne(x + dx, 0, 1 - l); y = borne(y + dy, 0, 1 - h) } else {
      if (prise.mode.includes('w')) { const nx = borne(x + dx, 0, x + l - MIN); l += x - nx; x = nx }
      if (prise.mode.includes('e')) l = borne(l + dx, MIN, 1 - x)
      if (prise.mode.includes('n')) { const ny = borne(y + dy, 0, y + h - MIN); h += y - ny; y = ny }
      if (prise.mode.includes('s')) h = borne(h + dy, MIN, 1 - y)
    }
    cadre = [x, y, l, h]
  }

  function clavier(e: KeyboardEvent) {
    const d = { ArrowLeft: [-0.01, 0], ArrowRight: [0.01, 0], ArrowUp: [0, -0.01], ArrowDown: [0, 0.01] }[e.key]
    if (!d) return
    e.preventDefault()
    const [x, y, l, h] = cadre
    cadre = e.shiftKey
      ? [x, y, borne(l + d[0], MIN, 1 - x), borne(h + d[1], MIN, 1 - y)]
      : [borne(x + d[0], 0, 1 - l), borne(y + d[1], 0, 1 - h), l, h]
  }

  function tourner() {
    rotation = (rotation + 90) % 360
    cadre = tournerCadre(cadre)
  }

  function reinitialiser() {
    cadre = CADRE_PLEIN
    brightness = contrast = saturation = 0
    filtre = ''
  }

  async function enregistrer() {
    enregistrement = true
    try {
      await pellicule.modifier(media, { rotation, edits: retouche })
      onclose()
    } catch (e) { notify.fail(e instanceof Error ? e.message : 'Enregistrement impossible.') } finally { enregistrement = false }
  }

  const touche = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); onclose() } }
</script>

<div class="pel-ret" role="dialog" aria-modal="true" aria-label="Retoucher la photo" use:pieger tabindex="-1" onkeydown={touche}>
  <header class="pel-vis-barre">
    <BoutonIcone icone="x" label="Annuler" raccourci="Échap" onclick={onclose} />
    <span class="grow pel-vis-titre">Retoucher · l’original reste intact</span>
    <Bouton variante="discret" compact onclick={reinitialiser} disabled={!retouche && rotation === media.rotation}>Réinitialiser</Bouton>
    <Bouton compact occupe={enregistrement} onclick={enregistrer}>Enregistrer</Bouton>
  </header>
  <div class="pel-ret-scene">
    {#if !img}<Loader />{/if}
    <div class="pel-ret-zone" role="presentation" bind:this={zone} hidden={!img} onpointermove={bouger} onpointerup={() => (prise = null)} onpointercancel={() => (prise = null)}>
      <canvas bind:this={toile} aria-label="Aperçu de la retouche" style:filter={filtreCss(retouche) || undefined}></canvas>
      {#if onglet === 'recadrer'}
        <button type="button" class="pel-ret-cadre" aria-label="Cadre : flèches pour déplacer, Maj et flèches pour redimensionner" onkeydown={clavier} onpointerdown={(e) => saisir(e, 'move')}
          style:left="{cadre[0] * 100}%" style:top="{cadre[1] * 100}%" style:width="{cadre[2] * 100}%" style:height="{cadre[3] * 100}%">
          {#each PRISES as p (p)}<span class="pel-ret-prise pel-ret-{p}" aria-hidden="true" onpointerdown={(e) => saisir(e, p)}></span>{/each}
        </button>
      {/if}
    </div>
  </div>
  <div class="pel-ret-outils">
    <Segments label="Outil" mode="onglets" apparence="onglets" bind:valeur={onglet} options={[{ valeur: 'recadrer', label: 'Recadrer', icone: 'recadre' }, { valeur: 'reglages', label: 'Réglages', icone: 'curseurs' }, { valeur: 'filtres', label: 'Filtres', icone: 'filtre' }]} />
    {#if onglet === 'recadrer'}
      <div class="pel-ret-ligne">
        <Bouton variante="contour" compact icone="actualise" onclick={tourner}>Faire pivoter</Bouton>
        <Bouton variante="discret" compact onclick={() => (cadre = CADRE_PLEIN)}>Image entière</Bouton>
      </div>
    {:else if onglet === 'reglages'}
      {#each reglages as r (r.label)}
        <label class="pel-ret-reglage"><span>{r.label}</span><input class="grow" type="range" min="-100" max="100" step="1" value={r.get()} oninput={(e) => r.set(Number(e.currentTarget.value))} ondblclick={() => r.set(0)} /><span class="v-mono">{r.get() > 0 ? '+' : ''}{r.get()}</span></label>
      {/each}
    {:else}
      <Segments label="Filtre" apparence="puces" bind:valeur={filtre} options={FILTRES.map((f) => ({ valeur: f.valeur, label: f.label }))} />
    {/if}
  </div>
</div>
