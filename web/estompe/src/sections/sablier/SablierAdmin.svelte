<script lang="ts">
  import { Segments } from '@plbls/ui-svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { ONGLETS, ongletDe } from './admin'
  import SablierAdminJournal from './SablierAdminJournal.svelte'
  import SablierAdminPersonnes from './SablierAdminPersonnes.svelte'
  import SablierAdminTotaux from './SablierAdminTotaux.svelte'
  import SablierAdminTrophees from './SablierAdminTrophees.svelte'
  import SablierPersonne from './SablierPersonne.svelte'
  import SablierTropheeEdition from './SablierTropheeEdition.svelte'

  let { onglet, detail }: { onglet?: string; detail?: string } = $props()
  const actif = $derived(ongletDe(onglet))
</script>

<div class="film-page sab" use:garderPlace>
  <div class="sab-page">
    <header class="sab-sec">
      <h1 class="sab-h1"><span class="sab-hl">Administration</span> des stats</h1>
      <Segments class="sab-onglets sab-onglets--liens" mode="liens" label="Administration" valeur={actif} options={ONGLETS.map((o) => ({ valeur: o.id, label: o.label, href: hrefs.stats('admin', o.id) }))} />
    </header>
    {#if actif === 'personnes' && detail}
      {#key detail}<SablierPersonne sub={detail} />{/key}
    {:else if actif === 'personnes'}
      <SablierAdminPersonnes />
    {:else if actif === 'totaux'}
      <SablierAdminTotaux />
    {:else if actif === 'journal'}
      <SablierAdminJournal />
    {:else if detail}
      {#key detail}<SablierTropheeEdition id={detail === 'nouveau' ? null : Number(detail)} />{/key}
    {:else}
      <SablierAdminTrophees />
    {/if}
  </div>
</div>
