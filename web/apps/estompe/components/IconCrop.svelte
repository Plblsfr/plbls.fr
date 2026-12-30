<script lang="ts">
  import { Modal, Icon, Bouton, Alerte } from '@plbls/ui-svelte'
  import { cropRect, squareAvatar, type Crop } from '../blocks/avatars/avatars.svelte'
  import { notify } from '../../../socle/lib/ui'

  let { file, titre, cote = 256, png = false, echec = 'Image illisible', note = '', carre = false, onconfirm, onclose }: { file: Blob; titre: string; cote?: number; png?: boolean; echec?: string; note?: string; carre?: boolean; onconfirm: (img: Blob) => void | Promise<void>; onclose: () => void } = $props()
  let occupe = $state(false)
  let erreur = $state('')

  const SIDE = 240
  let canvas = $state<HTMLCanvasElement>()
  let crop = $state<Crop>({ zoom: 1, x: 0, y: 0 })
  let bmp = $state<ImageBitmap>()
  let drag: { px: number; py: number } | null = null

  $effect(() => {
    let alive = true
    createImageBitmap(file).then((b) => { if (alive) bmp = b }, () => { notify.fail('Image illisible'); onclose() })
    return () => { alive = false }
  })
  $effect(() => {
    if (!bmp || !canvas) return
    const { sx, sy, size } = cropRect(bmp.width, bmp.height, crop)
    canvas.getContext('2d')!.drawImage(bmp, sx, sy, size, size, 0, 0, SIDE, SIDE)
  })

  // Faire glisser déplace l'image : le sens du mouvement est inversé par rapport à la fenêtre de recadrage.
  function move(e: PointerEvent) {
    if (!drag || !bmp) return
    const { size } = cropRect(bmp.width, bmp.height, crop)
    const k = (2 * size) / SIDE
    const dx = ((e.clientX - drag.px) * k) / Math.max(1, bmp.width - size)
    const dy = ((e.clientY - drag.py) * k) / Math.max(1, bmp.height - size)
    crop.x = Math.max(-1, Math.min(1, crop.x - dx))
    crop.y = Math.max(-1, Math.min(1, crop.y - dy))
    drag = { px: e.clientX, py: e.clientY }
  }
  async function ok() {
    occupe = true
    erreur = ''
    try { await onconfirm(await squareAvatar(file, cote, crop, png)) } catch { erreur = echec } finally { occupe = false }
  }
</script>

<Modal title={titre} {onclose}>
  <div class="ic">
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <canvas class="ic-c" class:carre bind:this={canvas} width={SIDE} height={SIDE} aria-label="Aperçu du recadrage : faire glisser pour déplacer"
      onpointerdown={(e) => { drag = { px: e.clientX, py: e.clientY }; e.currentTarget.setPointerCapture(e.pointerId) }} onpointermove={move} onpointerup={() => (drag = null)}></canvas>
    <label class="ic-zoom"><span class="v-mute"><Icon name="cherche" size={16} /></span><span class="v-lbl">Zoom</span><input class="grow" type="range" min="1" max="4" step="0.05" bind:value={crop.zoom} aria-label="Zoom" /><span class="v-mono">{crop.zoom.toLocaleString('fr-FR', { maximumFractionDigits: 1, minimumFractionDigits: 1 })}×</span></label>
    {#if note}<p class="v-note">{note}</p>{/if}
    <div class="v-actions ic-f">
      <Bouton variante="contour" onclick={onclose}>Annuler</Bouton>
      <Bouton {occupe} onclick={ok}>Valider</Bouton>
    </div>
  </div>
</Modal>

<style>
  .ic { display: flex; flex-direction: column; align-items: center; gap: 16px; }
  .ic-c { width: min(240px, 100%); aspect-ratio: 1; border-radius: 50%; touch-action: none; cursor: grab; box-shadow: 0 0 0 3px var(--surface), 0 0 0 4px var(--encre); }
  .ic-c.carre { border-radius: var(--r); }
  .ic-c:active { cursor: grabbing; }
  .ic-zoom { display: flex; align-items: center; gap: 8px; width: 100%; }
  .ic-zoom input { accent-color: var(--rose-fonce); min-width: 0; }
  .ic-zoom :global(svg) { display: block; }
  .ic-f { align-self: stretch; }
</style>
