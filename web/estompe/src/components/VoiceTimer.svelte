<script lang="ts">
  import { duree } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  
  let { since }: { since: number } = $props()
  let now = $state(Date.now())

  onMount(() => {
    const t = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(t)
  })
</script>

<span class="voice-timer" title="Présence dans le salon">{duree((now - since) / 1000)}</span>

<style>
  .voice-timer { flex: none; margin-left: auto; font-family: var(--f-mono); font-size: var(--t-min); font-weight: 400; color: var(--encre-2); font-variant-numeric: tabular-nums; }
</style>
