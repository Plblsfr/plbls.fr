<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { ia } from './ia.svelte'

  let { nom, format }: { nom: string; format: string } = $props()
  let url = $state('')
  let detruit = false

  void ia.urlMedia(untrack(() => nom), untrack(() => format)).then((u) => (detruit ? URL.revokeObjectURL(u) : (url = u))).catch(() => {})
  onDestroy(() => {
    detruit = true
    if (url) URL.revokeObjectURL(url)
  })
</script>

<div class="ia-video">{#if url}<video src={url} controls loop muted playsinline preload="metadata"></video>{/if}</div>

<style>
  .ia-video { width: min(420px, 100%); aspect-ratio: 16 / 9; border-radius: var(--r-m, 10px); overflow: hidden; background: var(--papier-2); }
  .ia-video video { width: 100%; height: 100%; object-fit: contain; display: block; background: #000; }
</style>
