<script lang="ts">
  import { Bouton, Icon, Attente } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import Entete from '../../components/Entete.svelte'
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

  let { section, id, detail, requete = '' }: { section?: string; id?: string; detail?: string; requete?: string } = $props()

  $effect(() => { const moi = app.meId || app.compte.sub; if (moi) untrack(() => void voyages.demarrer(moi)) })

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

{#snippet imprimer()}<Bouton onclick={() => window.print()}><Icon name="telecharge" size={16} />Imprimer</Bouton>{/snippet}

<div class="voy-espace">
  {#if section === 'vehicules'}<Entete titre="Mes véhicules" />
  {:else if section === 'v' && id && detail === 'feuille'}<Entete titre="Feuille de route" retour={{ label: 'Retour au voyage', href: hrefs.voyages('v', id, undefined, requete) }} action={voyages.ouvert?.id === id && !erreur ? imprimer : undefined} />
  {:else if (section === 'v' || section === 'partage') && id}<Entete titre="Voyage" retour={{ label: 'Mes voyages', href: hrefs.voyages() }} />
  {:else}<Entete titre="Mes voyages" />{/if}
  {#if section === 'vehicules'}
    <Vehicules />
  {:else if section === 'partage' && id}
    {#key `${id}:${message}`}<VoyagePartage {id} {message} />{/key}
  {:else if section === 'v' && id && detail === 'feuille'}
    <div class="voy-page" use:garderPlace><div class="voy-page-col voy-page-col--large">
      {#if voyages.ouvert?.id === id}
        <FeuilleDeRoute voyage={voyages.ouvert} gardeAt={voyages.horsLigne ? voyages.gardeAt : ''} />
      {:else}
        <Attente titre="Cette feuille de route ne s’ouvre pas" texte="Lecture de la feuille de route…" {erreur} reessayer={() => lire(id)} />
      {/if}
    </div></div>
  {:else if section === 'v' && id}
    <VoyageEditeur {id} />
  {:else}
    <VoyageListe />
  {/if}
</div>
