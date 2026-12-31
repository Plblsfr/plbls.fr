<script lang="ts">
  import type { Lieu } from '../lib/route.svelte'
  import Composes from '../sections/composes/Composes.svelte'
  import Deploiement from './Deploiement.svelte'
  import EtatServices from './EtatServices.svelte'
  import Variables from './Variables.svelte'

  let { onglet, ici }: { onglet: string; ici: Lieu } = $props()
</script>

{#if onglet === 'deploiement'}<Deploiement />{:else if onglet === 'composes'}<div class="ad-page"><Composes /></div>{:else if onglet === 'variables'}<Variables />{:else}<EtatServices genre={ici.id} uuid={ici.detail} vue={ici.suite} />{/if}
