<script lang="ts">
  import { Attente, Icon } from '@plbls/ui-svelte'
  import Avatar from '../components/Avatar.svelte'
  import { charger, nomPersonne, type Compte } from '../lib/acces.svelte'
  import { hrefs } from '../lib/route.svelte'
  import Telephones from '../components/Telephones.svelte'
  import { app } from '../lib/store.svelte'

  let { onglet }: { onglet: string } = $props()
  const administrent = charger<Compte[]>(() => (onglet === 'acces' ? '/administrators' : null))
</script>

<div class="ad-page">
  {#if onglet === 'acces'}
    <div class="ad-duo">
      <section class="ad-col" aria-labelledby="reg-admins">
        <h2 class="ad-h" id="reg-admins">Administrateurs</h2>
        <p class="ad-doux">Le rôle se donne et se retire dans Keycloak, nulle part ailleurs. Chaque administrateur entre ici avec la double authentification.</p>
        {#if administrent.data}
          <ul class="ad-carte">
            {#each administrent.data as c (c.sub)}
              <li><a class="ad-l b" href={hrefs.personne(c.sub)}><Avatar nom={nomPersonne(c)} cle={c.sub} /><span class="t"><b>{nomPersonne(c)}</b><small>{c.sub === app.moi?.sub ? 'C’est toi' : c.email}</small></span><Icon name="droite" size={16} /></a></li>
            {:else}<li class="ad-l ad-doux">Personne pour le moment.</li>{/each}
          </ul>
          <p class="v-note">Une personne apparaît ici après sa première connexion à Plbls avec ce rôle.</p>
        {:else}<Attente erreur={administrent.error} reessayer={administrent.reload} />{/if}
      </section>
      <Telephones />
    </div>
    <p class="v-note">Tanière {__APP_VERSION__}</p>
  {:else}
    {#await import('@plbls/ui-svelte/vitrine')}<Attente reessayer={() => {}} />{:then { default: Vitrine }}<Vitrine />{:catch}<Attente erreur="Les composants n’ont pas pu s’ouvrir." reessayer={() => location.reload()} />{/await}
  {/if}
</div>
