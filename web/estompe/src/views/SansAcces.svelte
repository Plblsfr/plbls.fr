<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import DemandeAcces from '../components/DemandeAcces.svelte'
  import Entete from '../components/Entete.svelte'
  import { estServiceADemander, SERVICES_A_DEMANDER } from '../lib/arrivee'
  import { hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'

  let { nom }: { nom: string } = $props()
  const service = $derived(estServiceADemander(nom) ? nom : undefined)
  const page = $derived(service ? SERVICES_A_DEMANDER[service] : { regie: 'Régie', admin: 'Administration', channel: 'Messages', dm: 'Messages' }[nom] ?? 'Plbls')
  const titre = $derived(service ? `Tu n'as pas encore accès à ${SERVICES_A_DEMANDER[service]}`
    : nom === 'regie' || nom === 'admin' ? 'Cette page est réservée aux administrateurs'
    : nom === 'channel' ? 'Ce salon n\'existe plus, ou tu n\'y as pas accès' : nom === 'dm' ? 'Cette conversation n\'existe plus, ou tu n\'y as pas accès' : 'Cette page n\'est pas disponible ici')
</script>

<Entete titre={page} />
<div class="acces acces-page">
  <div class="acces-carte">
    <span class="acces-pastille att" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h2>{titre}</h2>
    {#if service}
      {#key service}<DemandeAcces {service} onouvert={() => void app.rechargerServices()} />{/key}
    {/if}
    <a class="acces-second" href={hrefs.home()}>Retour à l'accueil</a>
  </div>
</div>
