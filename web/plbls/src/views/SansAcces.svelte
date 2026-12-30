<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import DemandeAcces from '../components/DemandeAcces.svelte'
  import Entete from '../../../socle/components/Entete.svelte'
  import { hrefs } from '../../../socle/lib/route.svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { serviceInscrit } from '../../../socle/registre'

  let { nom }: { nom: string } = $props()
  const service = $derived(serviceInscrit(nom))
  const page = $derived(service?.nom ?? { admin: 'Administration', channel: 'Messages', dm: 'Messages' }[nom] ?? 'Plbls')
  const titre = $derived(service ? `Tu n'as pas encore accès à ${service.nom}`
    : nom === 'admin' ? 'Cette page est réservée aux administrateurs'
    : nom === 'channel' ? 'Ce salon n\'existe plus, ou tu n\'y as pas accès' : nom === 'dm' ? 'Cette conversation n\'existe plus, ou tu n\'y as pas accès' : 'Cette page n\'est pas disponible ici')
</script>

<Entete titre={page} />
<div class="acces acces-page">
  <div class="acces-carte">
    <span class="acces-pastille att" aria-hidden="true"><Icon name="cadenas" size={22} /></span>
    <h2>{titre}</h2>
    {#if service}
      {#key service.id}<DemandeAcces service={service.id} onouvert={() => void app.rechargerServices()} />{/key}
    {/if}
    <a class="acces-second" href={hrefs.home()}>Retour à l'accueil</a>
  </div>
</div>
