<script lang="ts">
  import { Attente, ChampRecherche, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { router } from '../../lib/route.svelte'
  import { filtrerJournal, nomCible } from './admin'
  import { dateHeure } from '$plbls/sections/sablier/formats'
  import { messageDe, NOM_ACTION, type EntreeJournal } from '$plbls/sections/sablier/sablier'
  import { adminApi } from './api'

  let entrees = $state.raw<EntreeJournal[] | null>(null)
  let suite = $state<number | null>(null)
  let erreur = $state('')
  let attente = $state(false)
  const filtre = $derived(router.parametre('q'))

  async function charger(avant: number | null = null) {
    if (attente) return
    attente = true
    try {
      const page = await adminApi.journal(avant)
      entrees = avant && entrees ? [...entrees, ...page.entries] : page.entries
      suite = page.next_before
      erreur = ''
    } catch (e) {
      erreur = messageDe(e)
    } finally {
      attente = false
    }
  }
  onMount(() => { void charger() })
  const visibles = $derived(entrees ? filtrerJournal(entrees, filtre) : [])
</script>

<section class="sab-sec" aria-label="Journal des consultations">
  <h2 class="sab-h2">Qui a ouvert les stats de qui</h2>
  <p class="sab-note">Une ligne par ouverture des stats d’une personne par un admin, et par effacement. Le journal ne se modifie pas et ne s’efface pas d’ici.</p>
  {#if !entrees}
    <Attente titre="Les stats ne s’affichent pas" erreur={erreur} reessayer={() => charger()} texte="Lecture du journal…" />
  {:else if !entrees.length}
    <div class="sab-vide"><h2 class="sab-h2">Aucune consultation notée</h2></div>
  {:else}
    <ChampRecherche label="Admin ou personne consultée" bind:valeur={() => filtre, (v) => router.regler({ q: v })} />
    {#if visibles.length}
      <div class="sab-card sab-card--tableau">
        <table class="sab-table sab-table--liste sab-table--journal">
          <thead><tr><th scope="col">Date</th><th scope="col">Admin</th><th scope="col">Action</th><th scope="col">Personne</th></tr></thead>
          <tbody>
            {#each visibles as e (e.id)}<tr><td>{dateHeure(e.date)}</td><th scope="row"><PersonneCompte sub={e.admin_sub} nom={e.admin_name} /></th><td>{NOM_ACTION[e.action]}</td><td><PersonneCompte sub={e.target_sub} nom={nomCible(e)} /></td></tr>{/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="sab-note">Aucune ligne chargée ne correspond à ce filtre.</p>
    {/if}
    {#if erreur}<p class="sab-note sab-erreur" role="alert">{erreur}</p>{/if}
    {#if suite !== null}
      <div class="sab-ligne"><Bouton variante="contour" compact disabled={attente} onclick={() => void charger(suite)}>{attente ? 'Lecture…' : 'Plus anciens'}</Bouton></div>
    {/if}
  {/if}
</section>
