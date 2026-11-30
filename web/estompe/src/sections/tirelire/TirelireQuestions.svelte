<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { CleCategorie, Periode } from './api'
  import { titreDe } from './calculs'
  import { pluriel } from './formats'
  import TirelireCarte from './TirelireCarte.svelte'
  import { tirelire } from './tirelire.svelte'

  let { periode = null, frequentes = [] }: { periode?: Periode | null; frequentes?: CleCategorie[] } = $props()

  const total = $derived(tirelire.cartes.length)
  const courante = $derived(tirelire.aFaire[0] ?? null)
  const faites = $derived(total - tirelire.aFaire.length)
  const detaille = $derived(total <= 12)
</script>

<div class="tir-questions">
  <header class="tir-tete">
    <a class="tir-ib" href={hrefs.tirelire()} aria-label="Fermer"><Icon name="x" size={20} /></a>
    <h1 class="tir-tete-texte">À confirmer</h1>
    {#if courante}<span class="tir-note" style:padding-right="12px">{faites + 1} sur {total}</span>{/if}
  </header>

  {#if tirelire.questions === null && tirelire.erreurQuestions}
    <section class="tir-etat" role="alert">
      <span class="tir-rond"><Icon name="alerte" size={22} /></span>
      <h2>Questions indisponibles</h2>
      <p class="tir-texte">{tirelire.erreurQuestions}</p>
      <button class="tir-bouton tir-bouton--plein" onclick={() => void tirelire.chargerQuestions()}><Icon name="actualise" size={16} />Réessayer</button>
    </section>
  {:else if tirelire.questions === null}
    <div class="tir-etat"><Loader text="Chargement des questions…" /></div>
  {:else if courante}
    {#if detaille}
      <div class="tir-progression" role="progressbar" aria-label="Progression" aria-valuemin={0} aria-valuemax={total} aria-valuenow={faites}>
        {#each tirelire.cartes as c (c.operation.id)}<span class:tir-fait={tirelire.faites.has(c.operation.id)} class:tir-ici={c.operation.id === courante.operation.id}></span>{/each}
      </div>
    {:else}
      <div class="tir-progression" role="progressbar" aria-label="Progression" aria-valuemin={0} aria-valuemax={total} aria-valuenow={faites}>
        <span class="tir-fait" style:flex={faites}></span><span style:flex={total - faites}></span>
      </div>
    {/if}
    {#key courante.operation.id}
      <TirelireCarte carte={courante} categories={tirelire.categories} {frequentes} occupe={tirelire.occupe} erreur={tirelire.erreurReponse}
        onrepondre={(cle, demander) => void tirelire.repondre(courante, cle, demander)} />
    {/key}
  {:else}
    <section class="tir-fini" aria-live="polite">
      <span class="tir-fini-rond"><Icon name="ok" size={32} /></span>
      <h2>Tout est classé</h2>
      <p class="tir-texte">{tirelire.repondues ? `${pluriel(tirelire.repondues, 'réponse enregistrée', 'réponses enregistrées')}. ` : ''}{periode ? `${titreDe(periode)} est à jour.` : 'Tes dépenses sont à jour.'}</p>
      <a class="tir-bouton" href={hrefs.tirelire()}>Retour au mois</a>
    </section>
  {/if}
</div>
