<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import JournalAcces from '../components/acces/JournalAcces.svelte'
  import { charger, type Catalogue } from '../lib/acces.svelte'
  import Journal from '../sections/sentinelle/Journal.svelte'

  let { onglet }: { onglet: string } = $props()
  const catalogue = charger<Catalogue>(() => (onglet === 'administration' ? '/catalog' : null))
</script>

<div class="ad-page">
  {#if onglet === 'services'}<Journal />
  {:else if catalogue.data}<JournalAcces catalogue={catalogue.data} />
  {:else}<Attente erreur={catalogue.error} reessayer={catalogue.reload} />{/if}
</div>
