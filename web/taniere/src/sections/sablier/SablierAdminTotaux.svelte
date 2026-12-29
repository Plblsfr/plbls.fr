<script lang="ts">
  import { Attente } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { duree, jourCourt, nombre } from '$plbls/sections/sablier/formats'
  import { intitule } from '$plbls/sections/sablier/periodes'
  import { messageDe, type Totaux } from '$plbls/sections/sablier/sablier'
  import { adminApi } from './api'
  import SablierPeriode, { suivrePeriode } from '$plbls/sections/sablier/SablierPeriode.svelte'
  import { NavigationPeriode } from '$plbls/sections/sablier/sablier.svelte'
  import { barresParJour } from '$plbls/sections/sablier/stats'

  let totaux = $state.raw<Totaux | null>(null)
  let erreur = $state('')
  let tour = 0

  async function charger() {
    const moi = ++tour
    try {
      const t = await adminApi.totaux(etat.periode, etat.date)
      if (moi === tour) { totaux = t; erreur = '' }
    } catch (e) {
      if (moi === tour) erreur = messageDe(e)
    }
  }
  const etat = new NavigationPeriode(undefined, () => void charger())
  suivrePeriode(etat)
  onMount(() => {
    void charger()
    adminApi.totaux('all', etat.aujourdhui).then((t) => (etat.premierJour = t.from), () => {})
  })

  const tuiles = $derived(totaux ? [
    { label: totaux.active_people >= 2 ? 'Personnes actives' : 'Personne active', n: totaux.active_people, valeur: nombre(totaux.active_people) },
    { label: 'Temps actif', n: totaux.usage_seconds, valeur: duree(totaux.usage_seconds) },
    { label: 'Temps regardé', n: totaux.watched_seconds, valeur: duree(totaux.watched_seconds) },
    { label: totaux.messages >= 2 ? 'Messages envoyés' : 'Message envoyé', n: totaux.messages, valeur: nombre(totaux.messages) },
  ].filter((t) => t.n > 0) : [])
  const barres = $derived(totaux ? barresParJour({ period: totaux.period, from: totaux.from, to: totaux.to, by_day: totaux.by_day.map((j) => ({ day: j.day, seconds: j.usage_seconds })) }, etat.aujourdhui) : [])
</script>

<section class="sab-sec" aria-label="Totaux globaux">
  <SablierPeriode {etat} />
  {#if !totaux}
    <Attente titre="Les stats ne s’affichent pas" erreur={erreur} reessayer={() => charger()} texte="Calcul des totaux…" />
  {:else}
    {#if erreur}<Attente {erreur} reessayer={charger} />{/if}
    <p class="sab-note">{intitule(etat.periode, etat.date, etat.aujourdhui)} · tout plbls.fr, sans classement entre personnes</p>
    {#if tuiles.length}
      <div class="sab-g sab-g4">
        {#each tuiles as t (t.label)}<div class="sab-card"><div class="sab-tile"><span>{t.label}</span><b>{t.valeur}</b></div></div>{/each}
      </div>
      {#if barres.length && totaux.by_day.length >= 2}
        <div class="sab-card">
          <p class="sab-h3">Temps actif par jour</p>
          <div class="sab-barres" role="img" aria-label="Temps actif de tout le monde par jour, du {jourCourt(totaux.from)} au {jourCourt(totaux.to > etat.aujourdhui ? etat.aujourdhui : totaux.to)}">
            {#each barres as b, i (i)}<i class:off={!b.actif} style:height="{b.hauteur}%"></i>{/each}
          </div>
        </div>
      {/if}
    {:else}
      <div class="sab-vide"><h2 class="sab-h2">Aucune activité sur cette période</h2></div>
    {/if}
  {/if}
</section>
