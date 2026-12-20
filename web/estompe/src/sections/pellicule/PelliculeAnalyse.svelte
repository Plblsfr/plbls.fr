<script lang="ts">
  import { Alerte, Bouton, Progression, octets, pluriel } from '@plbls/ui-svelte'
  import { analyseur } from './analyseur.svelte'

  const v = $derived(analyseur.vision)
</script>

{#if !analyseur.disponible}
  <Alerte ton="info" titre="Analyse sur l’appareil">Les étiquettes et les visages sont reconnus par l’app Estompe pour Windows ou Android, sans rien envoyer à un service d’IA. Ici, tu profites du résultat.</Alerte>
{:else if !analyseur.actif}
  <Alerte ton="info" titre="Reconnaître le contenu et les visages">
    L’app télécharge une fois des modèles d’IA (environ {octets(390_000_000)}) puis analyse tes photos sur cet appareil. Rien n’est envoyé à un service d’IA.
    {#snippet action()}<Bouton compact onclick={() => analyseur.activer(true)}>Activer</Bouton>{/snippet}
  </Alerte>
{:else if analyseur.erreur}
  <Alerte ton="danger" titre="L’analyse s’est arrêtée">{analyseur.erreur}{#snippet action()}<Bouton variante="lien" compact onclick={() => analyseur.lancer()}>Réessayer</Bouton>{/snippet}</Alerte>
{:else if analyseur.enCours && v && !v.pret}
  <div class="pel-analyse">
    <span>Téléchargement des modèles : {octets(v.telecharge)} sur {octets(v.total)}</span>
    <Progression valeur={v.telecharge} max={v.total} label="Téléchargement des modèles" />
  </div>
{:else if analyseur.enCours && analyseur.restants}
  <div class="pel-analyse">
    <span class="grow">Analyse sur cet appareil : {pluriel(analyseur.restants, 'élément restant', 'éléments restants')}</span>
    <Bouton compact variante="contour" onclick={() => analyseur.activer(false)}>Arrêter</Bouton>
  </div>
{/if}
