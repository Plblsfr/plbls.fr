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

<section class="film-section">
  <div class="tete">
    <h2>Adresses bannies</h2>
    <Bouton variante="contour" compact onclick={bannirAutre}>Bannir une adresse</Bouton>
  </div>
  {#if !bannis.data}
    <Attente erreur={bannis.erreur} reessayer={bannis.lire} />
  {:else}
    {#if echec}<Alerte ton="attention">{echec}. Nouvel essai chaque minute.</Alerte>{/if}
    {#if bannis.data.bans.length}
      <ul>
        {#each bannis.data.bans as b (b.ip)}
          <li>
            <span class="texte"><strong>{b.ip}</strong><span class="v-note">{b.reason && `${b.reason} · `}le {quand(b.at)} par {app.nomDuCompte(b.by)}</span></span>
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

<style>
  .tete { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--espace-3); }
  ul { margin: 0; padding: 0; overflow: hidden; list-style: none; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  li { display: flex; align-items: center; gap: var(--espace-3); padding: var(--espace-3) var(--espace-4); }
  li + li { border-top: 1px solid var(--trait); }
  .texte { display: flex; flex: 1; flex-direction: column; min-width: 0; overflow-wrap: anywhere; }
</style>
