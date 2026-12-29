<script lang="ts">
  import Entete from '../../components/Entete.svelte'
  import { router, hrefs } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import SablierCollection from './SablierCollection.svelte'
  import SablierJeu from './SablierJeu.svelte'
  import SablierPartage from './SablierPartage.svelte'
  import SablierRecap from './SablierRecap.svelte'
  import SablierRecaps from './SablierRecaps.svelte'
  import type { NomSalon } from './stats'

  let { section, id }: { section?: string; id?: string } = $props()
  const recap = $derived(section === 'recaps' && id && /^\d+$/.test(id) ? Number(id) : null)
  const nomSalon: NomSalon = (serveur, salon) => app.details[serveur]?.channels.find((c) => c.id === salon)?.name ?? null
</script>

<Entete />
{#if section === 'recaps'}
  <SablierRecaps />
  {#if recap !== null}{#key recap}<SablierRecap id={recap} {nomSalon} onclose={() => router.remonter(hrefs.stats('recaps'), hrefs.stats())} />{/key}{/if}
{:else if section === 'trophees'}
  <SablierCollection />
{:else if section === 'partage'}
  <SablierPartage />
{:else}
  <SablierJeu />
{/if}
