<script lang="ts">
  import { Bouton, Icon } from '@plbls/ui-svelte'
  import { familleVideo, quantification, taille } from './ia'
  import { ia, texteErreur } from './ia.svelte'

  let { titre = 'Modèle', onerreur }: { titre?: string; onerreur: (m: string) => void } = $props()

  const modeles = $derived(ia.modelesVideo('modele'))
  const actif = $derived(ia.modeleVideoActif)
  const famille = $derived(familleVideo(actif))
  const local = $derived(modeles.find((m) => m.fichier === actif))
  const composants = $derived(ia.composantsVideo(actif))
</script>

<section>
  <h3>{titre}</h3>
  <p class="ia-detail">{[famille?.nom ?? 'Non reconnu', quantification(actif), local ? taille(local.taille) : null].filter(Boolean).join(' · ')}</p>
  {#each composants as c (c.role)}
    <div class="ia-ligne ia-composant">
      <span><Icon name={c.fichier ? 'check' : 'x'} size={14} /> {c.telechargement.libelle}</span>
      {#if !c.fichier}<Bouton variante="contour" compact icone="telecharge" disabled={ia.enRoute(c.telechargement)} onclick={() => ia.telecharger('videos', c.telechargement.depot, c.telechargement.fichier).catch((e) => onerreur(texteErreur(e)))}>{taille(c.telechargement.fichier.taille)}</Bouton>{/if}
    </div>
  {/each}
</section>

<style>
  .ia-composant span { display: inline-flex; align-items: center; gap: 6px; color: inherit; }
</style>
