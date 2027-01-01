<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import { ACTIONS, charger, enc, libellesPermissions, type Catalogue, type EntreeJournal } from '../../lib/acces.svelte'
  import { router } from '../../lib/route.svelte'
  import LigneJournal from './LigneJournal.svelte'

  let { catalogue }: { catalogue: Catalogue } = $props()
  const action = $derived(router.parametre('action'))
  const lignes = charger<EntreeJournal[]>(() => `/audit?limit=300${action ? `&action=${enc(action)}` : ''}`)
  const noms = $derived(libellesPermissions(catalogue))
</script>

<section class="ad-col" aria-label="Journal des accès">
  <div class="ad-rang">
    <select class="plbls-select" aria-label="Action" bind:value={() => action, (v) => router.regler({ action: v })}>
      <option value="">Toutes les actions</option>
      {#each Object.entries(ACTIONS) as [k, l] (k)}<option value={k}>{l}</option>{/each}
    </select>
  </div>
  {#if lignes.data === null}<Attente erreur={lignes.error} reessayer={lignes.reload} />
  {:else if lignes.data.length === 0}<p class="v-note">Aucune modification.</p>
  {:else}<ul class="ad-carte">{#each lignes.data as l (l.id)}<LigneJournal ligne={l} {noms} />{/each}</ul>{/if}
</section>
