<script lang="ts">
  import { Icon, Loader } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import type { ModePeriode, Reglage } from './api'
  import { tirelire } from './tirelire.svelte'

  let { reglage }: { reglage: Reglage | null } = $props()

  let mode = $state<ModePeriode | null>(null)
  let jour = $state<number | null>(null)
  let enCours = $state(false)
  let enregistre = $state(false)
  const choisi = $derived(mode ?? reglage?.period ?? 'calendaire')
  const debut = $derived(jour ?? reglage?.start_day ?? 1)
  const change = $derived(!!reglage && (choisi !== reglage.period || (choisi === 'jour' && debut !== reglage.start_day)))
  const JOURS = Array.from({ length: 28 }, (_, i) => i + 1)

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault()
    enCours = true
    enregistre = false
    try {
      if (await tirelire.changerReglage({ period: choisi, start_day: choisi === 'jour' ? debut : null })) { mode = null; jour = null; enregistre = true }
    } finally {
      enCours = false
    }
  }
</script>

<header class="tir-tete">
  <a class="tir-ib" href={hrefs.tirelire()} onclick={(e) => { e.preventDefault(); router.revenir(hrefs.tirelire()) }} aria-label="Retour"><Icon name="gauche" size={20} /></a>
  <h1 class="tir-tete-texte">Périodes</h1>
</header>

<div class="tir-corps tir-etroit">
  <p class="tir-texte">Une période regroupe les dépenses comptées ensemble sur l’accueil et dans l’évolution.</p>
  {#if !reglage && tirelire.erreurReglage}
    <p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurReglage}</p>
    <button class="tir-bouton" onclick={() => void tirelire.chargerReglage()}>Réessayer</button>
  {:else if !reglage}
    <Loader />
  {:else}
    <form onsubmit={enregistrer} style:display="flex" style:flex-direction="column" style:gap="16px">
      <fieldset class="tir-options">
        <legend class="tir-etiquette">Une période commence</legend>
        <label class="tir-option">
          <input type="radio" name="periode" value="calendaire" checked={choisi === 'calendaire'} onchange={() => (mode = 'calendaire')} />
          <span><span class="tir-fort">Le 1er du mois</span><span class="tir-note">Mois calendaire, du 1er au dernier jour</span></span>
        </label>
        <label class="tir-option">
          <input type="radio" name="periode" value="jour" checked={choisi === 'jour'} onchange={() => (mode = 'jour')} />
          <span>
            <span class="tir-fort">Un jour fixe</span><span class="tir-note">Par exemple le jour où tombe ton salaire</span>
            {#if choisi === 'jour'}
              <select aria-label="Jour de début" value={debut} onchange={(e) => (jour = Number(e.currentTarget.value))}>
                {#each JOURS as j (j)}<option value={j}>le {j === 1 ? '1er' : j} du mois</option>{/each}
              </select>
            {/if}
          </span>
        </label>
        <label class="tir-option">
          <input type="radio" name="periode" value="paie" checked={choisi === 'paie'} onchange={() => (mode = 'paie')} />
          <span><span class="tir-fort">Le jour de la paie</span><span class="tir-note">Détecté chaque mois : le jour du plus gros revenu reçu, sinon le 1er</span></span>
        </label>
      </fieldset>
      {#if tirelire.erreurReglage}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurReglage}</p>{/if}
      {#if enregistre && !change}<p class="tir-note" role="status">Réglage enregistré.</p>{/if}
      <button class="tir-bouton tir-bouton--plein" type="submit" disabled={!change || enCours}>{enCours ? 'Enregistrement…' : 'Enregistrer'}</button>
    </form>
  {/if}
</div>
