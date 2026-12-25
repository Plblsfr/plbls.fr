<script lang="ts">
  import { Segments } from '@plbls/ui-svelte'
  import Attente from './Attente.svelte'
  import { charger, type Catalogue } from '../../lib/acces.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import CatalogueVue from './CatalogueVue.svelte'
  import Comptes from './Comptes.svelte'
  import Groupes from './Groupes.svelte'
  import JournalAcces from './JournalAcces.svelte'
  import Roles from './Roles.svelte'

  const ONGLETS = { comptes: 'Comptes', roles: 'Rôles', groupes: 'Groupes', catalogue: 'Catalogue', journal: 'Journal' } as const
  type Onglet = keyof typeof ONGLETS
  const ordre = Object.keys(ONGLETS) as Onglet[]
  const onglet = $derived(ordre.find((o) => o === router.fiche) ?? 'comptes')
  const catalogue = charger<Catalogue>(() => '/catalog')
</script>

<div class="perm acc">
  <Segments class="acc-onglets" mode="onglets" id="acc-onglet" controle="acc-panneau" label="Gestion des accès" valeur={onglet} onchange={(v) => router.remplacer(hrefs.admin('acces', v))} options={ordre.map((o) => ({ valeur: o, label: ONGLETS[o] }))} />
  <div id="acc-panneau" role="tabpanel" aria-labelledby="acc-onglet-{onglet}">
    {#if catalogue.data === null}
      <Attente error={catalogue.error} retry={catalogue.reload} />
    {:else if onglet === 'comptes'}<Comptes catalogue={catalogue.data} />
    {:else if onglet === 'roles'}<Roles catalogue={catalogue.data} />
    {:else if onglet === 'groupes'}<Groupes catalogue={catalogue.data} />
    {:else if onglet === 'catalogue'}<CatalogueVue catalogue={catalogue.data} onChange={catalogue.reload} />
    {:else}<JournalAcces catalogue={catalogue.data} />{/if}
  </div>
</div>
