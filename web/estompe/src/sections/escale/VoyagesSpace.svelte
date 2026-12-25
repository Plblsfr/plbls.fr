<script lang="ts">
  import { Attente, Icon } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { messageOf } from '../../lib/ui'
  import FeuilleDeRoute from './FeuilleDeRoute.svelte'
  import VoyageEditeur from './VoyageEditeur.svelte'
  import VoyageListe from './VoyageListe.svelte'
  import VoyagePartage from './VoyagePartage.svelte'
  import Vehicules from './Vehicules.svelte'
  import { voyages } from './voyages.svelte'

  let { section, id, detail, requete = '' }: { section?: string; id?: string; detail?: string; requete?: string; onmenu?: () => void } = $props()

  $effect(() => { const moi = app.meId; if (moi) untrack(() => void voyages.demarrer(moi)) })

  const message = $derived(new URLSearchParams(requete).get('m') ?? '')
  let erreur = $state('')
  $effect(() => {
    if (section !== 'v' || !id || detail !== 'feuille') return
    erreur = ''
    const cible = id
    untrack(() => void lire(cible))
  })
  const lire = (cible: string) => voyages.ouvrir(cible).then(() => { erreur = '' }, (e) => { if (cible === id) erreur = messageOf(e, 'Voyages ne répond pas. Tes voyages ne sont pas effacés.') })
</script>

<div class="voy-espace">
  {#if section === 'vehicules'}
    <Vehicules />
  {:else if section === 'partage' && id}
    {#key `${id}:${message}`}<VoyagePartage {id} {message} />{/key}
  {:else if section === 'v' && id && detail === 'feuille'}
    <div class="voy-page" use:garderPlace><div class="voy-page-col voy-page-col--large">
      {#if voyages.ouvert?.id === id}
        <FeuilleDeRoute voyage={voyages.ouvert} gardeAt={voyages.horsLigne ? voyages.gardeAt : ''} retour={hrefs.voyages('v', id, undefined, requete)} />
      {:else}
        <a class="voy-retour" href={hrefs.voyages()} data-retour><Icon name="gauche" size={18} />Mes voyages</a>
        <Attente titre="Cette feuille de route ne s’ouvre pas" texte="Lecture de la feuille de route…" {erreur} reessayer={() => lire(id)} />
      {/if}
    </div></div>
  {:else if section === 'v' && id}
    <VoyageEditeur {id} />
  {:else}
    <VoyageListe />
  {/if}
</div>
