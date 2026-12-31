<script lang="ts">
  import type { Lieu } from '../lib/route.svelte'
  import Comptes from './Comptes.svelte'
  import Retours from './Retours.svelte'
  import Droits from './Droits.svelte'

  let { onglet, ici }: { onglet: string; ici: Lieu } = $props()
</script>

{#if onglet === 'roles'}<Droits />{:else if onglet === 'retours'}<Retours />{:else}<Comptes sub={ici.id} />{/if}
