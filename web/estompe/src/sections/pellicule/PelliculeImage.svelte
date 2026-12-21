<script lang="ts">
  import { source, type Media, type Variante } from './api'

  let { media, variante = 'thumbnail', alt = '', class: classe = '' }: { media: Media; variante?: Variante; alt?: string; class?: string } = $props()

  let visible = $state(false)
  let url = $state('')
  let rate = $state(false)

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
    if (urgent && media.thumbnail) source(media.id, 'thumbnail', true).then((u) => { if (!fini && !net) url = u }, () => {})
    source(media.id, variante, urgent).then((u) => { if (!fini) { net = true; url = u } }, () => { if (!fini) rate = true })
    return () => { fini = true }
  })
</script>

<span class="pel-img {classe}" use:observer data-rotation={media.rotation || undefined} style:--rotation="{media.rotation}deg">
  {#if url}<img src={url} {alt} draggable="false" onerror={() => (rate = true)} />{/if}
  {#if !url || rate}<span class="pel-img-attente" aria-hidden="true">{rate ? '!' : ''}</span>{/if}
</span>
