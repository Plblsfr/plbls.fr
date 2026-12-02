<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import QuaiVue from './QuaiVue.svelte'
  import QuaiService from './QuaiService.svelte'
  import QuaiCoffre from './QuaiCoffre.svelte'
  import QuaiJournal from './QuaiJournal.svelte'
  import QuaiImport from './QuaiImport.svelte'
  import QuaiRegistre from './QuaiRegistre.svelte'
  import QuaiDns from './QuaiDns.svelte'
  import QuaiSauvegardes from './QuaiSauvegardes.svelte'
  import QuaiSauvegardesReglages from './QuaiSauvegardesReglages.svelte'
  import QuaiSondes from './QuaiSondes.svelte'
  import QuaiAlertes from './QuaiAlertes.svelte'
  import { app } from '../../lib/store.svelte'
  import { permissionsQuai } from './quai'

  let { section, id, onmenu }: { section?: string; id?: string; onmenu: () => void } = $props()
  const droits = $derived(permissionsQuai(app.quai))
</script>

<header class="main-head main-head--service">
  <button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>
  <h1>Quai</h1>
</header>
{#if section === 'service' && id}
  {#key id}<QuaiService nom={id} {droits} />{/key}
{:else if section === 'coffre'}
  <QuaiCoffre portee={id} {droits} />
{:else if section === 'registre'}
  <QuaiRegistre {droits} />
{:else if section === 'dns'}
  <QuaiDns zone={id} />
{:else if section === 'backups' && id === 'reglages'}
  <QuaiSauvegardesReglages {droits} />
{:else if section === 'backups'}
  <QuaiSauvegardes {droits} />
{:else if section === 'sondes'}
  {#key id}<QuaiSondes {id} {droits} />{/key}
{:else if section === 'alertes'}
  <QuaiAlertes {droits} />
{:else if section === 'journal'}
  <QuaiJournal />
{:else if section === 'import' && droits.administrer}
  <QuaiImport />
{:else}
  <QuaiVue {droits} />
{/if}
