<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import { fermableParRetour } from '../../socle/lib/retour'
  import type { Categorie, CleCategorie, Operation, Portee } from './api'
  import { couleur, initiale, parJour, titreOperation } from './calculs'
  import { montant } from './formats'
  import TirelireChoix from './TirelireChoix.svelte'

  let { operations, jour, precisionDe, categories = null, occupe = false, erreur = '', onreclasser }: {
    operations: Operation[]; jour: (j: string) => string; precisionDe: (o: Operation) => string; categories?: Categorie[] | null; occupe?: boolean; erreur?: string
    onreclasser: (o: Operation, cle: CleCategorie, portee: Portee) => Promise<boolean>
  } = $props()

  let zone = $state<HTMLDivElement>()
  let ouverte = $state<number | null>(null)
  let essayee = $state<number | null>(null)
  let portee = $state<Portee>('operation')
  $effect(() => { if (ouverte !== null) return fermableParRetour(() => (ouverte = null)) })
  const jours = $derived(parJour(operations))
  const fond = (o: Operation) => `color-mix(in srgb, ${couleur(o.category ?? 'a_confirmer')} 28%, var(--surface))`
  const rangee = (id: number) => zone?.querySelector<HTMLElement>(`[data-op="${id}"]`)

  function ouvrir(o: Operation) {
    ouverte = ouverte === o.id ? null : o.id
    portee = 'operation'
  }

  async function choisir(o: Operation, cle: CleCategorie) {
    essayee = o.id
    const ids = jours.flatMap((j) => j.operations.map((x) => x.id))
    const i = ids.indexOf(o.id)
    const suite = ids[i + 1] ?? ids[i - 1]
    if (!(await onreclasser(o, cle, o.merchant_id === null ? 'operation' : portee))) return
    ouverte = null
    await tick()
    const cible = suite === undefined ? zone : rangee(suite)
    cible?.focus()
  }

  function echapper(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || ouverte === null) return
    e.preventDefault()
    rangee(ouverte)?.focus()
    ouverte = null
  }
</script>

<svelte:window onkeydown={echapper} />

<div class="tir-operations" bind:this={zone} tabindex="-1">
  {#each jours as j (j.jour)}
    <h2 class="tir-jour">{jour(j.jour)}</h2>
    {#each j.operations as o (o.id)}
      {@const nom = titreOperation(o)}
      {@const info = precisionDe(o)}
      <button class="tir-op" data-op={o.id} aria-expanded={ouverte === o.id} onclick={() => ouvrir(o)}>
        <span class="tir-op-initiale" style:background={fond(o)} aria-hidden="true">{initiale(nom)}</span>
        <span class="tir-op-texte"><span class="tir-op-nom">{nom}</span>{#if info}<span class="tir-op-info">{info}</span>{/if}</span>
        <span class="tir-op-montant" class:tir-credit={o.direction === 'credit'}>{montant(o.amount, o.direction)}</span>
      </button>
      {#if ouverte === o.id}
        <div class="tir-reclasser">
          <p class="tir-fort">Changer la catégorie</p>
          {#if o.merchant_id !== null}
            <div class="tir-portee" role="radiogroup" aria-label="Portée">
              <label><input type="radio" name="portee-{o.id}" value="operation" bind:group={portee} />Cette dépense seulement</label>
              <label><input type="radio" name="portee-{o.id}" value="merchant" bind:group={portee} />Tout {o.merchant_name ? `« ${o.merchant_name} »` : 'ce commerçant'}</label>
            </div>
          {/if}
          <TirelireChoix {categories} choisi={o.category} {occupe} libelle="Nouvelle catégorie" onchoisir={(cle) => void choisir(o, cle)} />
          {#if erreur && essayee === o.id}<p class="tir-alerte" role="alert" {@attach (n) => n.scrollIntoView({ block: 'nearest' })}><Icon name="alerte" size={18} />{erreur}</p>{/if}
        </div>
      {/if}
    {/each}
  {/each}
</div>
