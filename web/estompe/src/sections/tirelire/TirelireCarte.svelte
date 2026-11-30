<script lang="ts">
  import { untrack } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import type { Categorie, CleCategorie } from './api'
  import { choixDe, demanderParDefaut, nomDe, raisonDe, type Carte } from './calculs'
  import { jourCourt, montant } from './formats'
  import TirelireChoix from './TirelireChoix.svelte'

  let { carte, categories = null, frequentes = [], occupe = false, erreur = '', onrepondre }: { carte: Carte; categories?: Categorie[] | null; frequentes?: CleCategorie[]; occupe?: boolean; erreur?: string; onrepondre: (cle: CleCategorie, demander: boolean) => void } = $props()

  const q = $derived(carte.question)
  const o = $derived(carte.operation)
  const choix = $derived(choixDe(q, frequentes))
  let demander = $state(untrack(() => demanderParDefaut(carte.question)))
  let autre = $state(false)
  const nom = $derived(q.merchant_name?.trim() || o.label)
  const TYPES: Record<string, string> = { carte: 'paiement par carte', prelevement: 'prélèvement', virement: 'virement', virement_instantane: 'virement instantané', echeance_pret: 'échéance de prêt', cotisation: 'cotisation', autre: 'opération' }
</script>

<section class="tir-carte-q" aria-label="Opération à confirmer">
  <p class="tir-note">{jourCourt(o.date)} · {TYPES[o.type] ?? TYPES.autre}</p>
  <h2>{nom}</h2>
  <p class="tir-q-montant" class:tir-credit={o.direction === 'credit'}>{montant(o.amount, o.direction)}</p>
  <p class="tir-texte">{raisonDe(q, choix, categories)}</p>
</section>

<div class="tir-q-choix">
  {#if erreur}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{erreur}</p>{/if}
  {#if autre}
    <TirelireChoix {categories} {occupe} libelle="Toutes les catégories" onchoisir={(cle) => onrepondre(cle, demander)} />
    <button class="tir-lien" onclick={() => (autre = false)}>Revenir aux suggestions</button>
  {:else}
    <p class="tir-note tir-fort" id="choix-{o.id}">C’était plutôt…</p>
    <div class="tir-q-grands" role="group" aria-labelledby="choix-{o.id}">
      {#each choix as cle, i (cle)}
        <button class="tir-q-grand" class:tir-q-grand--plein={i === 0} disabled={occupe} onclick={() => onrepondre(cle, demander)}>{nomDe(cle, categories)}</button>
      {/each}
    </div>
    <button class="tir-lien" style:justify-content="center" disabled={occupe} onclick={() => (autre = true)}>Autre catégorie</button>
  {/if}
</div>

{#if q.merchant_id !== null}
  <label class="tir-case">
    <input type="checkbox" bind:checked={demander} />
    <span>
      <span class="tir-fort">Toujours me demander pour ce commerçant</span>
      <span class="tir-note">{demander ? 'Décoche pour appliquer ta réponse à toutes ses opérations' : 'Ta réponse vaudra pour toutes ses opérations'}</span>
    </span>
  </label>
{/if}
