<script lang="ts">
  import { Alerte, Bouton, Progression, octets, pluriel } from '@plbls/ui-svelte'
  import { platform } from '../../socle/lib/platform'
  import { analyseur } from './analyseur.svelte'
  import { pelliculeApi } from './api'

  const v = $derived(analyseur.vision)
  const Telechargements = /Android|Windows/.test(navigator.userAgent) ? platform.slots.login : undefined
  let attendent = $state(0)

  $effect(() => { if (!analyseur.actif) pelliculeApi.aAnalyser(1).then((r) => (attendent = r.remaining), () => {}) })
</script>

{#if !analyseur.actif}
  {#if attendent}
    {@const titre = `${pluriel(attendent, 'photo attend', 'photos attendent')} d’être reconnue${attendent > 1 ? 's' : ''}`}
    {#if !analyseur.disponible}
      <Alerte ton="info" {titre}>
        L’application Plbls pour Windows ou Android reconnaît les visages et ce qu’on voit sur tes photos, sans rien envoyer à un service d’IA.
        {#if Telechargements}<Telechargements />{/if}
      </Alerte>
    {:else}
      <Alerte ton="info" {titre}>
        L’application télécharge une fois des modèles d’IA (environ {octets(390_000_000)}) puis reconnaît les visages et ce qu’on voit sur tes photos, sur cet appareil. Rien n’est envoyé à un service d’IA.
        {#snippet action()}<Bouton compact onclick={() => analyseur.activer(true)}>Activer</Bouton>{/snippet}
      </Alerte>
    {/if}
  {/if}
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
