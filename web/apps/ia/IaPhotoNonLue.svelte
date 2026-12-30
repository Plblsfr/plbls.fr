<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { iaConseillee, projecteurPar, taille, tailleConseillee } from './ia'
  import { ia } from './ia.svelte'

  let { onchoisir }: { onchoisir: (fichier: string) => void } = $props()
  const lecteur = $derived(ia.modeles.find((m) => m.genre === 'texte' && !m.projecteur && projecteurPar(m.fichier, ia.modeles)))
  const conseil = $derived(iaConseillee(ia.materiel))
  const enRoute = $derived(ia.preparation?.genre === 'texte' && ia.preparation.enCours)
</script>

<Alerte ton="info">
  Cette IA ne lit pas les photos. {lecteur ? `${ia.nom(lecteur.fichier)} sait le faire.` : enRoute ? 'Une autre arrive, qui sait le faire.' : `${conseil.nom} sait le faire.`}
  {#snippet action()}
    {#if lecteur}<Bouton compact onclick={() => onchoisir(lecteur.fichier)}>Utiliser {ia.nom(lecteur.fichier)}</Bouton>
    {:else if !enRoute}<Bouton compact onclick={() => void ia.preparer('texte', conseil)}>Télécharger une IA qui lit les photos ({taille(tailleConseillee(conseil))})</Bouton>{/if}
  {/snippet}
</Alerte>
