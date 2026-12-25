<script lang="ts">
  import { Bouton, BoutonIcone, Icon } from '@plbls/ui-svelte'

  let { nom, ouvrir, telecharger }: { nom: string; ouvrir?: () => Promise<void>; telecharger: () => Promise<void> } = $props()

  let occupe = $state(false)

  async function lancer(f: () => Promise<void>) {
    occupe = true
    try { await f() } finally { occupe = false }
  }
</script>

<div class="grf-pdf">
  <Bouton variante="contour" {occupe} title={nom} onclick={() => void lancer(ouvrir ?? telecharger)}><Icon name={ouvrir ? 'file' : 'telecharge'} size={16} /><span class="v-ell">{ouvrir ? 'Ouvrir' : 'Télécharger'} {nom}</span></Bouton>
  {#if ouvrir}<BoutonIcone icone="telecharge" label="Télécharger {nom}" disabled={occupe} onclick={() => void lancer(telecharger)} />{/if}
</div>
