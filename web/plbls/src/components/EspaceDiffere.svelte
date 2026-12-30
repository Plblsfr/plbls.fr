<script lang="ts" generics="P extends Record<string, any>">
  import type { Component } from 'svelte'
  import { Bouton, Attente } from '@plbls/ui-svelte'
  import { ongletsService } from '../lib/ongletsservice'
  import { router } from '../../../socle/lib/route.svelte'
  import Entete from '../../../socle/components/Entete.svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { serviceInscrit } from '../../../socle/registre'
  import { nomDuService, type Service } from '../../../socle/lib/services'

  let { charger, service, dedans = false, ...props }: { charger: () => Promise<{ default: Component<P> }>; service?: Service; dedans?: boolean } & P = $props()
  // svelte-ignore state_referenced_locally
  let chargement = $state.raw(charger())
  async function recharger() {
    const essai = charger()
    await essai
    chargement = essai
  }

  const avecEntete = $derived(!dedans && !!ongletsService(router.page))
  const nom = $derived(service ? nomDuService(service) : '')
  const lisibleSansService = $derived(!!service && !!serviceInscrit(service)?.horsLigne)
  const enPanne = $derived(!!service && !!app.pannes[service] && !lisibleSansService)
  const attendu = $derived(!!service && !lisibleSansService && !!app.attentes[service] && !app.pannes[service])
</script>

{#if enPanne || attendu}
  {#if avecEntete}<Entete />{/if}
  <Attente titre="{nom} ne répond pas" texte="Ouverture de {nom}…" erreur={enPanne} reessayer={() => app.redemander()} />
{:else}
  {#await chargement}
    {#if avecEntete}<Entete />{/if}
    <Attente titre="Cette page n’a pas pu s’ouvrir" texte="Ouverture en cours…" reessayer={recharger} />
  {:then { default: Espace }}
    <Espace {...props as unknown as P} />
  {:catch}
    {#if avecEntete}<Entete />{/if}
    <Attente titre="Cette page n’a pas pu s’ouvrir" erreur="Vérifie ta connexion. Si ça dure, recharge l’app." reessayer={recharger}>
      {#snippet action()}<Bouton variante="contour" onclick={() => location.reload()}>Recharger l’app</Bouton>{/snippet}
    </Attente>
  {/await}
{/if}
