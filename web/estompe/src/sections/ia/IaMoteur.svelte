<script lang="ts">
  import { Alerte, Bouton, EtatVide } from '@plbls/ui-svelte'
  import type { Genre } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import IaTravaux from './IaTravaux.svelte'

  let { genre }: { genre: Genre } = $props()
  let erreur = $state('')
  const enCours = $derived(ia.travaux.some((t) => t.id === `moteur-${genre}`))

  async function installer() {
    erreur = ''
    try {
      await ia.installerMoteur(genre)
    } catch (e) {
      erreur = texteErreur(e)
    }
  }
</script>

<div class="ia-moteur">
  <EtatVide icone="etincelle" titre={genre === 'texte' ? 'Installer le moteur de texte' : 'Installer le moteur d’images'}>
    {genre === 'texte' ? 'llama.cpp' : 'stable-diffusion.cpp'} tourne sur cet appareil, avec la carte graphique (Vulkan) quand elle est disponible.
    Le moteur officiel est téléchargé une seule fois depuis GitHub (environ 30 Mo) puis vérifié.
    {#snippet action()}
      {#if !enCours}<Bouton onclick={installer}>Installer</Bouton>{/if}
    {/snippet}
  </EtatVide>
  <IaTravaux prefixe="moteur-{genre}" />
  {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
</div>

<style>
  .ia-moteur { display: flex; flex-direction: column; gap: var(--espace-3); max-width: 560px; margin: var(--espace-6) auto; padding: 0 var(--espace-4); }
</style>
