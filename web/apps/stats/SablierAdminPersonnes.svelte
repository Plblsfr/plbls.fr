<script lang="ts">
  import { Attente, Icon, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import PersonneCompte from '../../socle/components/PersonneCompte.svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefStats } from './adresses'
  import { nomDuCompte } from '../../socle/messagerie'
  import { notify } from '../../socle/lib/ui'
  import { avecCompte, filtrerPersonnes, nomPersonne, sansCompte } from './admin'
  import { admin } from './admin.svelte'
  import { confirmerEffacementDe } from './effacement'
  import { duree, ilYA, jourLocal, jourLong } from './formats'
  import type { Personne } from './sablier'
  import { sablier } from './sablier.svelte'

  const recherche = $derived(router.parametre('q'))
  let enCours = $state('')
  onMount(() => { void admin.charger() })

  const aujourdhui = jourLocal()
  const tous = $derived(admin.personnes ? filtrerPersonnes(admin.personnes.people, recherche, (p) => nomDuCompte(p.sub, '')) : [])
  const connus = $derived(avecCompte(tous))
  const orphelins = $derived(sansCompte(tous))
  const moi = $derived(sablier.moi?.sub)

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

  completerEntete(() => ({ recherche: { label: 'Chercher une personne', valeur: recherche, oninput: (v) => router.regler({ q: v }) } }))
</script>

{#if !admin.personnes}
  <Attente titre="Les stats ne s’affichent pas" erreur={admin.erreur} reessayer={() => admin.charger()} texte="Lecture des personnes…" />
{:else}
  <section class="sab-sec" aria-label="Personnes">
    <div class="sab-alerte"><Icon name="oeil" size={18} /><p>Ouvrir les stats d’une personne est noté au journal. Elle voit ton nom et la date dans « Partage et données ».</p></div>
    {#if connus.length}
      <div class="sab-card sab-card--tableau">
        <table class="sab-table sab-table--liste sab-table--personnes">
          <thead><tr><th scope="col">Personne</th><th scope="col">Dernière activité</th><th scope="col">Temps actif</th><th scope="col">Premier jour</th><th scope="col"><span class="v-sr">Ouvrir</span></th></tr></thead>
          <tbody>
            {#each connus as p (p.sub)}
              <tr>
                <th scope="row"><a class="sab-lien" href={hrefStats('admin', 'personnes', p.sub)}><span class="v-sr">Voir ses stats,</span> <PersonneCompte sub={p.sub} nom={nomPersonne(p)} detail />{#if p.sub === moi}<span class="sab-etiquette">toi</span>{/if}</a></th>
                <td>{ilYA(p.last_day, aujourdhui)}</td>
                <td class:sab-table-rien={!(p.active_seconds_total > 0)}>{p.active_seconds_total > 0 ? duree(p.active_seconds_total) : '—'}</td>
                <td class:sab-table-rien={!p.first_day}>{#if p.first_day}<span class="sab-seul">depuis le&nbsp;</span>{jourLong(p.first_day)}{:else}—{/if}</td>
                <td class="sab-table-action" aria-hidden="true"><Icon name="droite" size={18} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="sab-note">{recherche.trim() ? 'Personne ne correspond à cette recherche.' : 'Aucune personne avec un compte n’a de stats.'}</p>
    {/if}
  </section>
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
              <span class="sab-col sab-grow" style:gap="0"><b><PersonneCompte sub={p.sub} nom={nomPersonne(p)} detail /></b><span class="sab-note">{p.first_day && p.last_day ? `Stats du ${jourLong(p.first_day)} au ${jourLong(p.last_day)} · dernière activité ${ilYA(p.last_day, aujourdhui)}` : 'Aucune journée d’activité'}</span></span>
              <a class="plbls-button plbls-button--contour plbls-button--compact" href={hrefStats('admin', 'personnes', p.sub)} aria-label="Voir ses stats, {nomPersonne(p)}">Voir ses stats</a>
              <Bouton danger compact disabled={enCours === p.sub} onclick={() => void effacer(p)} aria-label="Effacer ses données…, {nomPersonne(p)}">Effacer ses données…</Bouton>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="sab-note">Aucune personne sans compte{recherche.trim() ? ' pour cette recherche' : ''}.</p>
      {/if}
    </section>
  {/if}
{/if}
