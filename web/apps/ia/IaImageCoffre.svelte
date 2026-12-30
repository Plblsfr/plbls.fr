<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import Lightbox from '../estompe/components/Lightbox.svelte'
  import { ia } from './ia.svelte'

  let { nom, alt }: { nom: string; alt: string } = $props()
  let url = $state('')
  let grand = $state(false)
  let detruit = false

  void ia.urlImage(untrack(() => nom)).then((u) => (detruit ? URL.revokeObjectURL(u) : (url = u))).catch(() => {})
  onDestroy(() => {
    detruit = true
    if (url) URL.revokeObjectURL(url)
  })
</script>

<button class="ia-image" title="Afficher en grand" onclick={() => (grand = true)}>{#if url}<img src={url} {alt} />{/if}</button>
{#if grand && url}<Lightbox src={url} name="{nom}.png" onclose={() => (grand = false)} />{/if}

<style>
  .ia-image { display: block; width: min(320px, 100%); aspect-ratio: 1; padding: 0; border: 0; border-radius: var(--r-m, 10px); overflow: hidden; background: var(--papier-2); cursor: zoom-in; }
  .ia-image img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
