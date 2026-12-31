<script lang="ts">
  import { Segments } from '@plbls/ui-svelte'
  import { familleDe, pageDe } from '../lib/menu'
  import { hrefs, type Lieu } from '../lib/route.svelte'
  import EntracteAdmin from '../sections/entracte/EntracteAdmin.svelte'
  import RegieCrossSeeds from '../sections/regie/RegieCrossSeeds.svelte'
  import RegieDeposits from '../sections/regie/RegieDeposits.svelte'
  import RegieDownloads from '../sections/regie/RegieDownloads.svelte'
  import RegieSheet from '../sections/regie/RegieSheet.svelte'
  import RegieTools from '../sections/regie/RegieTools.svelte'

  let { onglet, ici }: { onglet: string; ici: Lieu } = $props()
  const famille = $derived(familleDe(pageDe('medias'), onglet))
</script>

{#if famille?.[2]}
  <div class="vues"><Segments mode="liens" label={famille[1]} valeur={onglet} options={famille[2].map(([valeur, label]) => ({ valeur, label, href: hrefs.medias(valeur) }))} /></div>
{/if}
{#if onglet === 'torrents'}<RegieDownloads />
{:else if onglet === 'cross-seeds'}<RegieCrossSeeds />
{:else if onglet === 'depots'}<div class="ad-dedans"><RegieDeposits /></div>
{:else if onglet === 'fiche'}<div class="ad-dedans"><RegieSheet /></div>
{:else if onglet === 'outils'}<RegieTools />
{:else}<EntracteAdmin {onglet} id={ici.id} />{/if}

<style>
  .vues { padding: 18px 24px 0; }
  @media (max-width: 820px) { .vues { padding: 14px 16px 0; } }
</style>
