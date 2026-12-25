<script lang="ts">
  import { BoutonIcone, Icon } from '@plbls/ui-svelte'
  import DemandeAcces from '../components/DemandeAcces.svelte'
  import { estServiceADemander, SERVICES_A_DEMANDER } from '../lib/arrivee'
  import { hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'

  let { nom, entete = true, onmenu }: { nom: string; entete?: boolean; onmenu: () => void } = $props()
  const service = $derived(estServiceADemander(nom) ? nom : undefined)
  const titre = $derived(service ? `Tu n'as pas encore accès à ${SERVICES_A_DEMANDER[service]}`
    : nom === 'regie' || nom === 'admin' ? 'Cette page est réservée aux administrateurs'
    : nom === 'channel' ? 'Ce salon n\'existe plus, ou tu n\'y as pas accès' : nom === 'dm' ? 'Cette conversation n\'existe plus, ou tu n\'y as pas accès' : 'Cette page n\'est pas disponible ici')
</script>

{#if entete}<header class="main-head"><BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} /></header>{/if}
<div class="acces acces-page">
  <div class="acces-carte">
    <span class="acces-pastille att" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h1>{titre}</h1>
    {#if service}
      {#key service}<DemandeAcces {service} onouvert={() => void app.rechargerServices()} />{/key}
    {/if}
    <a class="acces-second" href={hrefs.home()}>Retour à l'accueil</a>
  </div>
</div>
