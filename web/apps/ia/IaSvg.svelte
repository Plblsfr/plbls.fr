<script lang="ts">
  import { Bouton } from '@plbls/ui-svelte'
  import Lightbox from '../estompe/components/Lightbox.svelte'
  import { telecharger } from '../../socle/lib/telechargements.svelte'

  let { svg, oncopier }: { svg: string; oncopier: (texte: string) => void } = $props()
  let grand = $state(false)
  const url = $derived(`data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`)
</script>

<button class="ia-svg" title="Afficher en grand" onclick={() => (grand = true)}><img src={url} alt="Dessin vectoriel" /></button>
<div class="ia-svg-actions">
  <Bouton variante="discret" compact icone="telecharge" onclick={() => void telecharger({ blob: new Blob([svg], { type: 'image/svg+xml' }), nom: 'image.svg' })}>Télécharger le SVG</Bouton>
  <Bouton variante="discret" compact icone="copie" onclick={() => oncopier(svg)}>Copier le code</Bouton>
  <span class="v-note">{(svg.length / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 0 })} Ko</span>
</div>
{#if grand}<Lightbox src={url} name="image.svg" onclose={() => (grand = false)} />{/if}

<style>
  .ia-svg { display: block; width: min(420px, 100%); padding: 0; border: 1px solid var(--trait); border-radius: var(--r-s); overflow: hidden; background: #fff; cursor: zoom-in; }
  .ia-svg img { width: 100%; height: auto; display: block; }
  .ia-svg-actions { display: flex; align-items: center; gap: 4px; margin-left: -8px; flex-wrap: wrap; }
</style>
