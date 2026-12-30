<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import { BoutonIcone, surcoucheOuverte } from '@plbls/ui-svelte'
  import { fermableParRetour } from '../../socle/lib/retour'
  import { colonne } from './interface.svelte'

  let { titre, onfermer, children }: { titre: string; onfermer: () => void; children: Snippet } = $props()
  let panneau: HTMLElement
  const etroit = $derived(!colonne.large)
  $effect(() => { if (etroit) return fermableParRetour(() => onfermer()) })

  onMount(() => {
    const avant = document.activeElement
    if (etroit) panneau.focus({ preventScroll: true })
    return () => { if (avant instanceof HTMLElement && avant.isConnected && (panneau.contains(document.activeElement) || document.activeElement === document.body)) avant.focus({ preventScroll: true }) }
  })
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && etroit && !e.defaultPrevented && !surcoucheOuverte()) onfermer() }} />

{#if etroit}<button type="button" class="ia-voile" aria-label="Fermer {titre}" tabindex="-1" onclick={onfermer}></button>{/if}
<aside class="ia-panneau" aria-label={titre} tabindex="-1" bind:this={panneau}>
  <div class="ia-ligne ia-panneau-tete"><h2>{titre}</h2><BoutonIcone icone="x" label="Fermer" onclick={onfermer} /></div>
  {@render children()}
</aside>
