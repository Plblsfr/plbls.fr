<script lang="ts">
  import Entete from '../../socle/components/Entete.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefStats } from './adresses'
  import { sablier } from './sablier.svelte'
  import SablierAdmin from './SablierAdmin.svelte'
  import SablierCollection from './SablierCollection.svelte'
  import SablierJeu from './SablierJeu.svelte'
  import SablierPartage from './SablierPartage.svelte'
  import SablierRecap from './SablierRecap.svelte'
  import SablierRecaps from './SablierRecaps.svelte'

  let { section, id, detail }: { section?: string; id?: string; detail?: string } = $props()
  const recap = $derived(section === 'recaps' && id && /^\d+$/.test(id) ? Number(id) : null)
</script>

<Entete titre={section === 'admin' && sablier.moi?.permissions.admin ? 'Administration des stats' : undefined} />
{#if section === 'recaps'}
  <SablierRecaps />
  {#if recap !== null}{#key recap}<SablierRecap id={recap} onclose={() => router.remonter(hrefStats('recaps'), hrefStats())} />{/key}{/if}
{:else if section === 'trophees'}
  <SablierCollection />
{:else if section === 'partage'}
  <SablierPartage />
{:else if section === 'admin' && sablier.moi?.permissions.admin}
  <SablierAdmin onglet={id} {detail} />
{:else}
  <SablierJeu />
{/if}
