<script lang="ts" generics="P extends Record<string, any>">
  import type { Component } from 'svelte'
  import { Alerte, Bouton, Loader } from '@plbls/ui-svelte'
  import { ongletsService } from '../lib/ongletsservice'
  import { router } from '../lib/route.svelte'
  import Entete from './Entete.svelte'

  let { charger, ...props }: { charger: () => Promise<{ default: Component<P> }> } & P = $props()
  // svelte-ignore state_referenced_locally
  const chargement = charger()
</script>

{#await chargement}
  {#if ongletsService(router.current)}<Entete />{/if}
  <div class="attente"><Loader label="Ouverture en cours" /></div>
{:then { default: Espace }}
  <Espace {...props as unknown as P} />
{:catch}
  <div class="attente">
    <Alerte ton="danger">Cette page n'a pas pu être chargée. Vérifie ta connexion, puis recharge l'app.</Alerte>
    <Bouton onclick={() => location.reload()}>Recharger</Bouton>
  </div>
{/await}

<style>
  .attente { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 16px; padding: 24px; }
</style>
