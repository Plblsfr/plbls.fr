<script lang="ts">
  import { Alerte, Attente, Bouton, EtatVide, Icon } from '@plbls/ui-svelte'
  import { aTraiter } from '../lib/atraiter.svelte'

  let { page = false }: { page?: boolean } = $props()

  const VISIBLES = 6
  let tout = $state(false)
  const lignes = $derived(page || tout || aTraiter.lignes.length <= VISIBLES + 1 ? aTraiter.lignes : aTraiter.lignes.slice(0, VISIBLES))
  const reste = $derived(aTraiter.lignes.length - lignes.length)
  $effect(() => { if (page) void aTraiter.relire() })
</script>

{#if page && aTraiter.lu && aTraiter.echec && aTraiter.lignes.length}
  <Alerte ton="attention">{aTraiter.echec}{#snippet action()}<Bouton variante="lien" compact onclick={() => aTraiter.relire()}>Réessayer</Bouton>{/snippet}</Alerte>
{/if}
{#if aTraiter.lignes.length}
  <section class="v-card at" aria-labelledby={page ? undefined : 'h-a-traiter'} aria-label={page ? 'À traiter' : undefined}>
    {#if !page}<h3 id="h-a-traiter">À traiter</h3>{/if}
    <ul>
      {#each lignes as l (l.cle)}
        <li>
          <a href={l.href}>
            <span class="at-icone" aria-hidden="true"><Icon name={l.icone} size={16} /></span>
            <span class="at-corps"><b>{l.texte}</b><span class="v-ell">{l.detail}</span></span>
            <span class="at-suite" aria-hidden="true"><Icon name="droite" size={16} /></span>
          </a>
        </li>
      {/each}
    </ul>
    {#if reste > 0}<button class="v-btn sm ghost" onclick={() => (tout = true)}>Voir les {reste} autres</button>{/if}
  </section>
{:else if page}
  {#if !aTraiter.lu || aTraiter.echec}
    <Attente texte="Lecture de ce qui attend…" erreur={aTraiter.echec} reessayer={aTraiter.relire} />
  {:else}
    <EtatVide icone="ok" titre="Rien n'attend" texte="Les demandes d'accès, les signalements et les pannes s'affichent ici." />
  {/if}
{/if}

<style>
  .at { display: flex; flex-direction: column; gap: 12px; padding: 18px; }
  h3 { margin: 0; font-size: 15px; font-weight: 700; }
  ul { display: flex; flex-direction: column; gap: 2px; margin: 0 -6px; padding: 0; list-style: none; }
  a { display: flex; align-items: center; gap: 12px; min-height: 44px; padding: 8px; border-radius: var(--r-s); color: var(--encre); text-decoration: none; transition: background var(--d) var(--sortie); }
  a:hover { background: var(--papier-2); }
  a:focus-visible { outline: none; box-shadow: var(--anneau); }
  .at-icone { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: var(--r-s); background: var(--attention-fond); color: var(--attention); }
  .at-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; font-size: 14px; }
  .at-corps b { overflow-wrap: anywhere; }
  .at-corps span { color: var(--gris); }
  .at-suite { display: inline-flex; flex: none; color: var(--gris); }
  button { align-self: flex-start; }
</style>
