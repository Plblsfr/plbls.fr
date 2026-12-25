<script lang="ts">
  import { Alerte, Bouton, Loader } from '@plbls/ui-svelte'
  import Entete from '../../components/Entete.svelte'
  import { platform } from '../../lib/platform'
  import { ia, texteErreur } from './ia.svelte'
  import IaAccueil from './IaAccueil.svelte'
  import IaAtelier from './IaAtelier.svelte'
  import IaBibliotheque from './IaBibliotheque.svelte'
  import IaDiscussion from './IaDiscussion.svelte'
  import IaImages from './IaImages.svelte'
  import IaModeles from './IaModeles.svelte'
  import IaParametres from './IaParametres.svelte'
  import IaVideos from './IaVideos.svelte'
  import IaVerrou from './IaVerrou.svelte'

  let { section }: { section?: string } = $props()
  let erreur = $state('')
  const TITRES: Record<string, string> = { bibliotheque: 'Bibliothèque', modeles: 'Modèles', parametres: 'Réglages de l’IA', atelier: 'Atelier', images: 'Images', videos: 'Vidéos' }
  const titre = $derived(!section ? 'Accueil de l’IA' : (TITRES[section] ?? (section.startsWith('a-') ? 'Atelier' : 'Discussion')))

  const charger = () => ia.actualiser().then(() => (erreur = ''), (e) => (erreur = texteErreur(e)))
  void charger()

  const activite = () => ia.activite()
</script>

<svelte:window onpointerdown={activite} onkeydown={activite} />

<div class="ia-espace">
  <Entete {titre} />
  {#if erreur}
    <div class="acces"><div class="acces-carte"><Alerte ton="danger">{erreur}</Alerte><Bouton onclick={charger}>Réessayer</Bouton></div></div>
  {:else if !ia.etat}
    <div class="acces"><Loader /></div>
  {:else if !ia.ouvert}
    <IaVerrou />
  {:else if !section}
    <IaAccueil />
  {:else if section === 'bibliotheque'}
    <IaBibliotheque />
  {:else if section === 'modeles'}
    <IaModeles importable={!!platform.ia?.importer} />
  {:else if section === 'parametres'}
    <IaParametres />
  {:else if (section === 'atelier' || section?.startsWith('a-')) && ia.etat.outils}
    <IaAtelier id={section?.startsWith('a-') ? section.slice(2) : undefined} />
  {:else if section === 'images' && ia.etat.images.disponible}
    <IaImages />
  {:else if section === 'videos' && ia.etat.images.disponible}
    <IaVideos />
  {:else}
    <IaDiscussion id={section?.startsWith('c-') ? section.slice(2) : undefined} />
  {/if}
</div>

<style>
  .ia-espace { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .ia-espace :global {
    .ia-atelier { flex: 1; min-height: 0; display: flex; position: relative; }
    .ia-centre { flex: 1; min-width: 0; display: flex; flex-direction: column; }
    .ia-saisie { display: flex; flex-direction: column; gap: 8px; width: 100%; max-width: calc(720px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: 0 var(--espace-4) var(--espace-4); }
    .ia-boite { display: flex; flex-direction: column; gap: 8px; padding: 8px; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); }
    .ia-boite:focus-within { border-color: var(--trait-fort); }
    .ia-saisie-ligne { display: flex; gap: 8px; align-items: flex-end; }
    .ia-saisie textarea { min-height: 40px; max-height: 40vh; field-sizing: content; resize: none; border: 0; outline: 0; background: transparent; color: var(--encre); font: inherit; padding: 9px 4px; box-sizing: border-box; }
    .ia-pieces { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
    .ia-pieces li { display: inline-flex; align-items: center; gap: 6px; max-width: 260px; }
    .ia-pieces img { width: 28px; height: 28px; object-fit: cover; border-radius: var(--r-xs); }
    .ia-joindre { cursor: pointer; width: 40px; height: 40px; border-radius: 999px; }
    .ia-envoi { width: 40px; height: 40px; border-radius: 999px; background: var(--rose-fonce); color: var(--papier); }
    .ia-envoi:disabled { background: var(--papier-3); color: var(--gris); }
    .ia-md table { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; margin: 8px 0; font-size: 13px; }
    .ia-md th, .ia-md td { border: 1px solid var(--trait); padding: 4px 8px; text-align: left; vertical-align: top; }
    .ia-md th { background: var(--papier-2); font-weight: 600; }
    .ia-md h1, .ia-md h2, .ia-md h3, .ia-md h4 { margin: 14px 0 6px; line-height: 1.3; }
    .ia-md h1 { font-size: 19px; }
    .ia-md h2 { font-size: 17px; }
    .ia-md h3, .ia-md h4 { font-size: 15px; }
    .ia-md hr { border: 0; border-top: 1px solid var(--trait); margin: 12px 0; }
    .ia-panneau { flex: none; width: 300px; box-sizing: border-box; overflow-y: auto; padding: var(--espace-4) var(--espace-4) var(--espace-6); display: flex; flex-direction: column; gap: var(--espace-6); border-left: 1px solid var(--trait); background: var(--surface); font-size: 13.5px; }
    .ia-panneau section { display: flex; flex-direction: column; gap: 10px; }
    .ia-panneau h2 { margin: 0; font-size: 12px; font-weight: 600; color: var(--gris); }
    .ia-panneau input[type='range'] { width: 100%; accent-color: var(--rose-fonce); }
    .ia-detail { margin: 0; color: var(--gris); }
    .ia-etat { margin: 0; display: flex; align-items: center; gap: 8px; color: var(--gris); }
    .ia-point { width: 8px; height: 8px; border-radius: 999px; background: var(--trait-fort); }
    .ia-point.pret { background: var(--rose-fonce); }
    .ia-ligne { display: flex; justify-content: space-between; gap: 8px; }
    .ia-ligne span + span { color: var(--gris); }
    .ia-panneau .ia-ligne { align-items: center; }
    .entete-outils .ia-bascule, .ia-panneau .ia-fermer { display: none; }
  }
  @media (max-width: 1180px) {
    .ia-espace :global {
      .entete-outils .ia-bascule, .ia-panneau .ia-fermer { display: inline-flex; }
      .ia-panneau { display: none; position: absolute; top: 0; right: 0; bottom: 0; z-index: 5; width: min(320px, 100%); box-shadow: var(--o3); }
      .ia-panneau.ouvert { display: flex; }
    }
  }
</style>
