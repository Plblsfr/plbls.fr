<script lang="ts">
  import { Bouton, Icon } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import Entete from '../../components/Entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import FeuilleDeRoute from './FeuilleDeRoute.svelte'
  import VoyageEditeur from './VoyageEditeur.svelte'
  import VoyageListe from './VoyageListe.svelte'
  import VoyagePartage from './VoyagePartage.svelte'
  import Vehicules from './Vehicules.svelte'
  import { voyages } from './voyages.svelte'

  let { section, id, detail, requete = '' }: { section?: string; id?: string; detail?: string; requete?: string } = $props()

  $effect(() => { const moi = app.meId; if (moi) untrack(() => void voyages.demarrer(moi)) })

  const message = $derived(new URLSearchParams(requete).get('m') ?? '')
  let erreur = $state('')
  $effect(() => {
    if (section !== 'v' || !id || detail !== 'feuille') return
    erreur = ''
    const cible = id
    untrack(() => void voyages.ouvrir(cible).catch(() => { erreur = 'Cette feuille de route n’est pas disponible.' }))
  })
</script>

{#snippet imprimer()}<Bouton onclick={() => window.print()}><Icon name="telecharge" size={16} />Imprimer</Bouton>{/snippet}

<div class="voy-espace">
  {#if section === 'vehicules'}<Entete titre="Mes véhicules" />
  {:else if section === 'v' && id && detail === 'feuille'}<Entete titre="Feuille de route" retour={{ label: 'Retour au voyage', href: hrefs.voyages('v', id) }} action={voyages.ouvert?.id === id && !erreur ? imprimer : undefined} />
  {:else if (section === 'v' || section === 'partage') && id}<Entete titre="Voyage" retour={{ label: 'Mes voyages', href: hrefs.voyages() }} />
  {:else}<Entete titre="Mes voyages" />{/if}
  {#if section === 'vehicules'}
    <Vehicules />
  {:else if section === 'partage' && id}
    {#key `${id}:${message}`}<VoyagePartage {id} {message} />{/key}
  {:else if section === 'v' && id && detail === 'feuille'}
    <div class="voy-page"><div class="voy-page-col voy-page-col--large">
      {#if erreur}
        <p class="v-note" role="alert">{erreur}</p>
      {:else if voyages.ouvert?.id === id}
        <FeuilleDeRoute voyage={voyages.ouvert} gardeAt={voyages.horsLigne ? voyages.gardeAt : ''} />
      {:else}
        <p class="voy-lab" role="status">Chargement…</p>
      {/if}
    </div></div>
  {:else if section === 'v' && id}
    <VoyageEditeur {id} />
  {:else}
    <VoyageListe />
  {/if}
</div>
