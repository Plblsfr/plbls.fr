<script lang="ts">
  import { Alerte, Attente, Bouton } from '@plbls/ui-svelte'
  import Entete from '../../socle/components/Entete.svelte'
  import { platform } from '../../socle/lib/platform'
  import { direErreur } from './ia'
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
  const titre = $derived(!section ? 'Accueil de l’IA' : (TITRES[section] ?? { a: 'Atelier', i: 'Images', v: 'Vidéos' }[section.split('-')[0]] ?? 'Discussion'))

  const charger = () => ia.actualiser().then(() => (erreur = ''), (e) => (erreur = direErreur(texteErreur(e))?.texte ?? ''))
  void charger()
  $effect(() => { ia.nouveau = false })

  let derniere = 0
  function activite() {
    if (Date.now() - derniere < 1000 && !ia.bientot) return
    derniere = Date.now()
    ia.activite()
  }
</script>

<svelte:window onpointerdown={activite} onkeydown={activite} onwheel={activite} ontouchmove={activite} />

<div class="ia-espace">
  <Entete {titre} />
  {#if ia.bientot && ia.ouvert}<div class="ia-bientot"><Alerte ton="attention">L’IA se verrouille dans une minute.{#snippet action()}<Bouton compact onclick={activite}>Rester</Bouton>{/snippet}</Alerte></div>{/if}
  {#if erreur || !ia.etat}
    <Attente titre="L’IA ne s’ouvre pas" {erreur} reessayer={charger} texte="Ouverture de l’IA…" />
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
  {:else if (section === 'images' || section.startsWith('i-')) && ia.etat.images.disponible}
    <IaImages nom={section.startsWith('i-') ? section.slice(2) : undefined} />
  {:else if (section === 'videos' || section.startsWith('v-')) && ia.etat.images.disponible}
    <IaVideos nom={section.startsWith('v-') ? section.slice(2) : undefined} />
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
    .ia-boite { display: flex; flex-direction: column; gap: 4px; padding: 8px; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); }
    .ia-boite:focus-within { border-color: var(--trait-fort); }
    .ia-saisie-ligne { display: flex; gap: 6px; align-items: center; min-width: 0; }
    .ia-saisie-ligne > * { flex: none; }
    .ia-saisie-ligne > .ia-choix { flex: 0 1 auto; min-width: 72px; max-width: 260px; }
    .ia-saisie-ligne > .plbls-button { min-height: max(36px, var(--cible)); }
    .ia-choix .v-ell { min-width: 0; }
    .ia-fin { display: flex; gap: 6px; margin-left: auto; }
    .ia-saisie textarea { display: block; width: 100%; min-height: 40px; max-height: 40vh; field-sizing: content; resize: none; border: 0; outline: 0; background: transparent; color: var(--encre); font: inherit; font-size: 16px; padding: 9px 6px; box-sizing: border-box; }
    .ia-pieces { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
    .ia-pieces li { display: inline-flex; align-items: center; gap: 6px; max-width: 260px; }
    .ia-pieces img { width: 28px; height: 28px; object-fit: cover; border-radius: var(--r-xs); }
    .ia-joindre { width: max(40px, var(--cible)); height: max(40px, var(--cible)); border-radius: 999px; }
    .ia-envoi { width: max(40px, var(--cible)); height: max(40px, var(--cible)); border-radius: 999px; background: var(--rose-fonce); color: var(--sur-rose-fonce); }
    .ia-dicter { width: max(40px, var(--cible)); height: max(40px, var(--cible)); border-radius: 999px; }
    .ia-envoi:disabled { background: var(--papier-3); color: var(--gris); }
    .ia-md table { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; margin: 8px 0; font-size: 14px; }
    .ia-md th, .ia-md td { border: 1px solid var(--trait); padding: 4px 8px; text-align: left; vertical-align: top; }
    .ia-md th { background: var(--papier-2); font-weight: 600; }
    .ia-md h1, .ia-md h2, .ia-md h3, .ia-md h4 { margin: 14px 0 6px; line-height: 1.3; }
    .ia-md h1 { font-size: 19px; }
    .ia-md h2 { font-size: 17px; }
    .ia-md h3, .ia-md h4 { font-size: 15px; }
    .ia-md ul, .ia-md ol { padding-left: 24px; list-style: revert; }
    .ia-md hr { border: 0; border-top: 1px solid var(--trait); margin: 12px 0; }
    .ia-panneau { flex: none; width: 300px; box-sizing: border-box; overflow-y: auto; padding: var(--espace-4) var(--espace-4) var(--espace-6); display: flex; flex-direction: column; gap: var(--espace-6); border-left: 1px solid var(--trait); background: var(--surface); font-size: 14px; }
    .ia-panneau section { display: flex; flex-direction: column; gap: 10px; }
    .ia-panneau:focus { outline: none; }
    .ia-panneau h2, .ia-panneau h3 { margin: 0; font-size: 14px; font-weight: 600; color: var(--gris); }
    .ia-panneau-tete h2 { color: var(--encre); font-size: 16px; }
    .ia-technique { font-size: 14px; }
    .ia-technique summary { display: flex; align-items: center; min-height: max(36px, var(--cible)); cursor: pointer; font-weight: 600; }
    .ia-technique summary::before { content: ''; width: 6px; height: 6px; margin: 0 10px 0 4px; border: solid currentColor; border-width: 0 2px 2px 0; transform: rotate(-45deg); transition: transform var(--d) var(--sortie); }
    .ia-technique[open] > summary::before { transform: rotate(45deg); }
    .ia-technique p { margin: 0; overflow-wrap: anywhere; }
    .ia-panneau .ia-technique[open] { display: flex; flex-direction: column; gap: var(--espace-4); }
    .ia-bientot { flex: none; padding: 8px var(--espace-4) 0; }
    .ia-panneau input[type='range'] { width: 100%; min-height: var(--cible); accent-color: var(--rose-fonce); }
    .ia-detail { margin: 0; color: var(--gris); }
    .ia-etat { margin: 0; display: flex; align-items: center; gap: 8px; color: var(--gris); }
    .ia-point { width: 8px; height: 8px; border-radius: 999px; background: var(--trait-fort); }
    .ia-point.pret { background: var(--rose-fonce); }
    .ia-ligne { display: flex; justify-content: space-between; gap: 8px; }
    .ia-ligne span + span { color: var(--gris); }
    .ia-panneau .ia-ligne { align-items: center; }
  }
  @media (max-width: 1180px) {
    .ia-espace :global {
      .ia-voile { position: absolute; inset: 0; z-index: 4; padding: 0; border: 0; background: color-mix(in srgb, #000 35%, transparent); }
      .ia-panneau { position: absolute; top: 0; right: 0; bottom: 0; z-index: 5; width: min(320px, calc(100% - 40px)); box-shadow: var(--o3); }
    }
  }
  @media (max-width: 620px) {
    .ia-espace :global(.ia-saisie-ligne :is(.ia-choix, .ia-regler) > .icon:first-child) { display: none; }
  }
  @media (max-height: 420px) {
    .ia-espace :global(.ia-saisie textarea) { max-height: 104px; }
  }
</style>
