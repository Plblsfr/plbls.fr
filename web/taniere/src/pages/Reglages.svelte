<script lang="ts">
  import { Alerte, Attente } from '@plbls/ui-svelte'
  import Avatar from '../components/Avatar.svelte'
  import { charger, nomPersonne, type Compte } from '../lib/acces.svelte'
  import { hrefs } from '../lib/route.svelte'
  import Telephones from '../components/Telephones.svelte'
  import { app } from '../lib/store.svelte'

  let { onglet }: { onglet: string } = $props()
  const administrent = charger<Compte[]>(() => (onglet === 'administrateurs' ? '/administrators' : null))
</script>

<div class="ad-page">
  {#if onglet === 'administrateurs'}
    <Alerte icone="cle">Le rôle administrateur se donne et se retire dans Keycloak, nulle part ailleurs. Chaque administrateur entre ici avec la double authentification.</Alerte>
    {#if administrent.data}
      <ul class="ad-carte">
        {#each administrent.data as c (c.sub)}
          <li><a class="ad-l b" href={hrefs.personne(c.sub)}><Avatar nom={nomPersonne(c)} cle={c.sub} /><span class="t"><b>{nomPersonne(c)}</b><small>{c.sub === app.moi?.sub ? 'C’est toi' : c.email}</small></span></a></li>
        {:else}<li class="ad-l ad-doux">Personne pour le moment.</li>{/each}
      </ul>
      <p class="v-note">Une personne apparaît ici après sa première connexion à Plbls avec ce rôle.</p>
    {:else}<Attente erreur={administrent.error} reessayer={administrent.reload} />{/if}
    <p class="v-note">Tanière {__APP_VERSION__}</p>
  {:else if onglet === 'telephones'}<Telephones />
  {:else}
    {#await import('@plbls/ui-svelte/vitrine')}<Attente reessayer={() => {}} />{:then { default: Vitrine }}<Vitrine />{:catch}<Attente erreur="Les composants n’ont pas pu s’ouvrir." reessayer={() => location.reload()} />{/await}
  {/if}
</div>
