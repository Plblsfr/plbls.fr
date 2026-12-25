<script lang="ts">
  import { Bouton, Icon, Interrupteur } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import type { Categorie, CleCategorie } from './api'
  import { demanderParDefaut, estCle, nomDe, porteeReponse, raisonDe, type Carte } from './calculs'
  import { jourCourt, montant } from './formats'
  import TirelireChoix from './TirelireChoix.svelte'

  let { carte, categories = null, occupe = false, erreur = '', onrepondre }: { carte: Carte; categories?: Categorie[] | null; occupe?: boolean; erreur?: string; onrepondre: (cle: CleCategorie, demander: boolean) => void } = $props()

  const q = $derived(carte.question)
  const o = $derived(carte.operation)
  const idee = $derived(q.suggestion && estCle(q.suggestion) ? q.suggestion : null)
  let demander = $state(untrack(() => demanderParDefaut(carte.question)))
  const nom = $derived(q.merchant_name?.trim() || o.label)
  const TYPES: Record<string, string> = { carte: 'paiement par carte', prelevement: 'prélèvement', virement: 'virement', virement_instantane: 'virement instantané', echeance_pret: 'échéance de prêt', cotisation: 'cotisation', autre: 'opération' }
</script>

<section class="tir-carte-q" aria-label="Dépense à classer">
  <p class="tir-note">{jourCourt(o.date)} · {TYPES[o.type] ?? TYPES.autre}</p>
  <h2>{nom}</h2>
  <p class="tir-q-montant" class:tir-credit={o.direction === 'credit'}>{montant(o.amount, o.direction)}</p>
  <p class="tir-texte">{raisonDe(q)}</p>
</section>

<div class="tir-q-choix">
  {#if erreur}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{erreur}</p>{/if}
  {#if idee}
    <p class="tir-note tir-fort">C’était plutôt…</p>
    <Bouton bloc class="tir-q-idee" disabled={occupe} onclick={() => onrepondre(idee, demander)}>{nomDe(idee, categories)}</Bouton>
  {/if}
  <TirelireChoix {categories} {occupe} sauf={idee} libelle="Toutes les catégories" onchoisir={(cle) => onrepondre(cle, demander)} />
  {#if q.merchant_id !== null}
    <Interrupteur class="tir-case" bind:checked={demander}>
      <span class="tir-fort">Toujours me demander pour ce commerçant</span>
      <span class="tir-note">{porteeReponse(demander, q.count)}</span>
    </Interrupteur>
  {/if}
</div>
