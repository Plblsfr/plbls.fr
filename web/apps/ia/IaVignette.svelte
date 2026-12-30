<script lang="ts">
  import { onMount } from 'svelte'
  import { Icon } from '@plbls/ui-svelte'
  import { quandVisible } from '../../socle/lib/visible'
  import type { Production } from './ia'
  import { ia } from './ia.svelte'

  let { p }: { p: Production } = $props()
  const ICONES = { discussion: 'bulle', image: 'image', video: 'film', atelier: 'dossier' } as const
  let cadre: HTMLElement
  let url = $state('')

  onMount(() => {
    if (p.genre !== 'image' && p.genre !== 'video') return
    let detruit = false
    const arreter = quandVisible(cadre, () => void (p.genre === 'image' ? ia.urlImage(p.id) : ia.urlMedia(p.id, p.format ?? 'video/webm')).then((u) => (detruit ? URL.revokeObjectURL(u) : (url = u)), () => {}))
    return () => {
      detruit = true
      arreter()
      if (url) URL.revokeObjectURL(url)
    }
  })
</script>

<span class="ia-mini" bind:this={cadre} aria-hidden="true">
  {#if url && p.genre === 'image'}<img src={url} alt="" />{:else if url}<video src={url} muted playsinline preload="metadata"></video>{:else}<Icon name={ICONES[p.genre]} size={18} />{/if}
</span>

<style>
  .ia-mini { flex: none; display: grid; place-items: center; width: 44px; height: 44px; overflow: hidden; border-radius: var(--r-s); background: var(--papier-2); color: var(--gris); }
  .ia-mini > :global(:is(img, video)) { width: 100%; height: 100%; object-fit: cover; }
</style>
