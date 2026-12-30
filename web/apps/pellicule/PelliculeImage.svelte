<script lang="ts">
  import { sourceVue, type Media } from './api'
  import { charger, dessiner, filtreCss } from './retouche'

  let { media, variante = 'thumbnail', alt = '', class: classe = '' }: { media: Media; variante?: 'thumbnail' | 'preview' | 'original'; alt?: string; class?: string } = $props()

  let visible = $state(false)
  let url = $state('')
  let rate = $state(false)
  let toile = $state<HTMLCanvasElement>()
  const retouche = $derived(media.rendered ? null : media.edits)

  const observer = (el: HTMLElement) => {
    const o = new IntersectionObserver(([e]) => { if (e.isIntersecting) { visible = true; o.disconnect() } }, { root: el.closest('.pel-defile'), rootMargin: '600px' })
    o.observe(el)
    return { destroy: () => o.disconnect() }
  }

  $effect(() => {
    if (!visible) return
    const prete = variante === 'thumbnail' ? media.thumbnail : variante === 'preview' ? media.preview : true
    if (!prete) { url = ''; return }
    let fini = false
    let net = false
    rate = false
    const urgent = variante === 'preview'
    if (urgent && media.thumbnail) sourceVue(media, 'thumbnail', true).then((u) => { if (!fini && !net) url = u }, () => {})
    sourceVue(media, variante, urgent).then((u) => { if (!fini) { net = true; url = u } }, () => { if (!fini) rate = true })
    return () => { fini = true }
  })

  $effect(() => {
    const c = toile, r = retouche, rotation = media.rotation
    if (!c || !url || !r) return
    let fini = false
    charger(url).then((img) => { if (!fini) dessiner(c, img, rotation, r.crop) }, () => { if (!fini) rate = true })
    return () => { fini = true }
  })
</script>

<span class="pel-img {classe}" use:observer data-rotation={(!retouche && media.rotation) || undefined} style:--rotation="{retouche ? 0 : media.rotation}deg">
  {#if url && retouche}<canvas bind:this={toile} aria-label={alt || undefined} style:filter={filtreCss(retouche) || undefined}></canvas>
  {:else if url}<img src={url} {alt} draggable="false" onerror={() => (rate = true)} />{/if}
  {#if !url || rate}<span class="pel-img-attente" aria-hidden="true">{rate ? '!' : ''}</span>{/if}
</span>
