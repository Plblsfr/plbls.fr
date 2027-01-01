<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import JournalAcces from '../components/acces/JournalAcces.svelte'
  import { charger, type Catalogue } from '../lib/acces.svelte'
  import Bannis from '../sections/sentinelle/Bannis.svelte'
  import Failles from '../sections/sentinelle/Failles.svelte'
  import Journal from '../sections/sentinelle/Journal.svelte'
  import SentinelleAdmin from '../sections/sentinelle/SentinelleAdmin.svelte'

  let { onglet }: { onglet: string } = $props()
  const catalogue = charger<Catalogue>(() => (onglet === 'administration' ? '/catalog' : null))
</script>

<div class="ad-page">
  {#if onglet === 'journal'}<Journal />
  {:else if onglet === 'bannies'}<Bannis />
  {:else if onglet === 'failles'}<Failles />
  {:else if onglet !== 'administration'}<SentinelleAdmin />
  {:else if catalogue.data}<JournalAcces catalogue={catalogue.data} />
  {:else}<Attente erreur={catalogue.error} reessayer={catalogue.reload} />{/if}
</div>
