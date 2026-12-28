<script lang="ts">
  import { Attente, Icon, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '$plbls/lib/ui'
  import { nomPersonne, sansCompte } from './admin'
  import { admin } from './admin.svelte'
  import { confirmerEffacementDe } from '$plbls/sections/sablier/effacement'
  import { duree, ilYA, jourLocal, jourLong } from '$plbls/sections/sablier/formats'
  import type { Personne } from '$plbls/sections/sablier/sablier'

  let enCours = $state('')
  onMount(() => { void admin.charger() })

  const aujourdhui = jourLocal()
  const orphelins = $derived(sansCompte(admin.personnes?.people ?? []))

  async function effacer(p: Personne) {
    if (enCours || !(await confirmerEffacementDe(nomPersonne(p)))) return
    enCours = p.sub
    try {
      await admin.effacer(p.sub)
      notify.ok(`Les données de ${nomPersonne(p)} sont effacées.`)
    } catch (e) {
      notify.error(e, 'Les données n’ont pas pu être effacées')
    } finally {
      enCours = ''
    }
  }

</script>

{#if !admin.personnes}
  <Attente titre="Les stats ne s’affichent pas" erreur={admin.erreur} reessayer={() => admin.charger()} texte="Lecture des personnes…" />
{:else}
  {#if orphelins.length || admin.personnes.directory === 'local'}
    <section class="sab-sec" aria-label="Personnes sans compte">
      <div class="sab-tete"><h2 class="sab-h2">Personnes sans compte</h2><p class="sab-note">Des stats existent, mais le compte n’existe plus.</p></div>
      {#if admin.personnes.directory === 'local'}
        <div class="sab-alerte" role="note"><Icon name="alerte" size={18} /><p>La liste des comptes ne répond pas : celle-ci est approximative. Un compte déjà vu connecté puis supprimé n’y figure pas.</p></div>
      {/if}
      {#if orphelins.length}
        <ul class="sab-card sab-card--serre">
          {#each orphelins as p (p.sub)}
            <li class="sab-reg sab-reg--fixe sab-reg--souple">
              <span class="sab-col sab-grow" style:gap="0"><b><PersonneCompte sub={p.sub} nom={nomPersonne(p)} /></b><span class="sab-note">{p.first_day && p.last_day ? `Stats du ${jourLong(p.first_day)} au ${jourLong(p.last_day)} · dernière activité ${ilYA(p.last_day, aujourdhui)}` : 'Aucune journée d’activité'}</span></span>
              <a class="plbls-button plbls-button--contour plbls-button--compact" href={hrefs.statistiques(p.sub)} aria-label="Voir ses stats, {nomPersonne(p)}">Voir ses stats</a>
              <Bouton danger compact disabled={enCours === p.sub} onclick={() => void effacer(p)} aria-label="Effacer ses données…, {nomPersonne(p)}">Effacer ses données…</Bouton>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="sab-note">Aucune personne sans compte.</p>
      {/if}
    </section>
  {/if}
{/if}
