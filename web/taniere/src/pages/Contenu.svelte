<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import { notify } from '$plbls/lib/ui'
  import BadgeAdmin from '../blocks/badges/BadgeAdmin.svelte'
  import EcrireAuxGens from '../components/EcrireAuxGens.svelte'
  import EvenementsAdmin from '../components/evenements/EvenementsAdmin.svelte'
  import NouveautesAdmin from '../components/nouveautes/NouveautesAdmin.svelte'
  import Serveurs from '../components/Serveurs.svelte'
  import { api } from '../lib/api'
  import type { Lieu } from '../lib/route.svelte'
  import SablierAdminJournal from '../sections/sablier/SablierAdminJournal.svelte'
  import SablierAdminTotaux from '../sections/sablier/SablierAdminTotaux.svelte'
  import SablierAdminTrophees from '../sections/sablier/SablierAdminTrophees.svelte'
  import SablierSansCompte from '../sections/sablier/SablierSansCompte.svelte'
  import SablierTropheeEdition from '../sections/sablier/SablierTropheeEdition.svelte'

  let { onglet, ici }: { onglet: string; ici: Lieu } = $props()
  const badges = new Lecture(() => api.adminBadges())
  $effect(() => { if (onglet === 'badges') void badges.lire() })
</script>

{#if onglet === 'trophees' || onglet === 'statistiques'}
  <div class="ad-dedans film-page sab"><div class="sab-page">
    {#if onglet === 'statistiques'}<SablierAdminTotaux /><SablierSansCompte /><SablierAdminJournal />
    {:else if ici.id}{#key ici.id}<SablierTropheeEdition id={ici.id === 'nouveau' ? null : Number(ici.id)} />{/key}
    {:else}<SablierAdminTrophees />{/if}
  </div></div>
{:else}
  <div class="ad-page">
    {#if onglet === 'nouveautes'}<NouveautesAdmin />
    {:else if onglet === 'evenements'}<EvenementsAdmin />
    {:else if onglet === 'messages'}<EcrireAuxGens />
    {:else if onglet === 'serveurs'}<Serveurs />
    {:else if badges.data}<BadgeAdmin badges={badges.data} reload={badges.lire} fail={(e) => notify.error(e, 'L’action n’a pas abouti. Réessaie.')} />
    {:else}<Attente texte="Lecture des badges…" erreur={badges.erreur} reessayer={badges.lire} />{/if}
  </div>
{/if}
