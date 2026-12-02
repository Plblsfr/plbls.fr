<script lang="ts">
  import QuaiVue from './QuaiVue.svelte'
  import QuaiService from './QuaiService.svelte'
  import QuaiServiceFormulaire from './QuaiServiceFormulaire.svelte'
  import QuaiCoffre from './QuaiCoffre.svelte'
  import QuaiJournal from './QuaiJournal.svelte'
  import QuaiImport from './QuaiImport.svelte'
  import QuaiRegistre from './QuaiRegistre.svelte'
  import QuaiDns from './QuaiDns.svelte'
  import QuaiSauvegardes from './QuaiSauvegardes.svelte'
  import QuaiSauvegardesReglages from './QuaiSauvegardesReglages.svelte'
  import QuaiSondes from './QuaiSondes.svelte'
  import QuaiAlertes from './QuaiAlertes.svelte'
  import QuaiMiseAJour from './QuaiMiseAJour.svelte'
  import { permissionsQuai, type QuaiDroits } from './quai'

  let { section, id, permissions }: { section?: string; id?: string; permissions: QuaiDroits | null | undefined } = $props()
  const droits = $derived(permissionsQuai(permissions))
</script>

{#if section === 'service' && id}
  {#key id}<QuaiService nom={id} {droits} />{/key}
{:else if section === 'service-nouveau' && droits.administrer}
  <QuaiServiceFormulaire {droits} />
{:else if section === 'service-modifier' && id}
  {#key id}{#if droits.administrer}<QuaiServiceFormulaire nom={id} {droits} />{:else}<QuaiService nom={id} {droits} />{/if}{/key}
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
{:else if section === 'mise-a-jour'}
  <QuaiMiseAJour {droits} />
{:else if section === 'import' && droits.administrer}
  <QuaiImport />
{:else}
  <QuaiVue {droits} />
{/if}
