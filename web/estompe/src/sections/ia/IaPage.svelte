<script lang="ts">
  import { Alerte, Bouton, Loader } from '@plbls/ui-svelte'
  import { platform } from '../../lib/platform'
  import { ia, texteErreur } from './ia.svelte'
  import IaDiscussion from './IaDiscussion.svelte'
  import IaImages from './IaImages.svelte'
  import IaModeles from './IaModeles.svelte'
  import IaVerrou from './IaVerrou.svelte'

  let { section, onmenu }: { section?: string; onmenu: () => void } = $props()
  let erreur = $state('')

  const charger = () => ia.actualiser().then(() => (erreur = ''), (e) => (erreur = texteErreur(e)))
  void charger()

  const activite = () => ia.activite()
</script>

<svelte:window onpointerdown={activite} onkeydown={activite} />

<div class="ia-espace">
  {#if erreur}
    <div class="acces"><div class="acces-carte"><Alerte ton="danger">{erreur}</Alerte><Bouton onclick={charger}>Réessayer</Bouton></div></div>
  {:else if !ia.etat}
    <div class="acces"><Loader /></div>
  {:else if !ia.ouvert}
    <IaVerrou />
  {:else if section === 'modeles'}
    <IaModeles {onmenu} importable={!!platform.ia?.importer} />
  {:else if section === 'images' && ia.etat.images.disponible}
    <IaImages {onmenu} />
  {:else}
    <IaDiscussion id={section?.startsWith('c-') ? section.slice(2) : undefined} {onmenu} />
  {/if}
</div>

<style>
  .ia-espace { display: flex; flex-direction: column; height: 100%; min-height: 0; }
</style>
