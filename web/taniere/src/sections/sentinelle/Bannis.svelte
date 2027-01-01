<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Etiquette } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { app } from '../../lib/store.svelte'
  import { bannirAutre, bannis, debannir } from './bannis.svelte'
  import { quand } from './phrases'

  let occupe = $state('')
  const echec = $derived(bannis.data?.bans.find((b) => b.error)?.error)

  async function retirer(b: Parameters<typeof debannir>[0]) {
    occupe = b.ip
    await debannir(b)
    occupe = ''
  }

  onMount(() => { void bannis.lire() })
</script>

<section class="ad-col">
  <div class="ad-rang">
    <h2 class="ad-h ad-grow">Adresses bannies</h2>
    <Bouton variante="contour" compact onclick={bannirAutre}>Bannir une adresse</Bouton>
  </div>
  {#if !bannis.data}
    <Attente erreur={bannis.erreur} reessayer={bannis.lire} />
  {:else}
    {#if echec}<Alerte ton="attention">{echec}. Nouvel essai chaque minute.</Alerte>{/if}
    {#if bannis.data.bans.length}
      <ul class="ad-carte">
        {#each bannis.data.bans as b (b.ip)}
          <li class="ad-l">
            <span class="t"><b>{b.ip}</b><small>{b.reason && `${b.reason} · `}le {quand(b.at)} par {app.nomDuCompte(b.by)}</small></span>
            {#if b.removing}<Etiquette ton="attention">Retrait en attente</Etiquette>
            {:else}
              {#if !b.applied || !b.vps}<Etiquette ton="attention">En attente{b.applied ? ' sur le VPS' : b.vps ? ' chez Cloudflare' : ''}</Etiquette>{/if}
              <Bouton variante="contour" compact occupe={occupe === b.ip} aria-label="Débannir {b.ip}" onclick={() => retirer(b)}>Débannir</Bouton>
            {/if}
          </li>
        {/each}
      </ul>
    {:else}
      <EtatVide icone="bouclier">Aucune adresse bannie.</EtatVide>
    {/if}
  {/if}
</section>
