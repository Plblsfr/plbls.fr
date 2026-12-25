<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs } from '../../lib/route.svelte'
  import type { Categorie, CleCategorie, DetailCategorie, Operation, Portee } from './api'
  import { couleur, initiale, parJour, titreDe, titreOperation } from './calculs'
  import { eurosRonds, jourDeSemaine, montant, pourcent } from './formats'
  import TirelireChoix from './TirelireChoix.svelte'
  import { hrefMois } from './vues'

  let { detail, part = null, moyenne = null, categories = null, retour, occupe = false, erreur = '', onreclasser }: {
    detail: DetailCategorie; part?: number | null; moyenne?: number | null; categories?: Categorie[] | null; retour?: string; occupe?: boolean; erreur?: string
    onreclasser: (o: Operation, cle: CleCategorie, portee: Portee) => Promise<boolean>
  } = $props()

  let ouverte = $state<number | null>(null)
  let essayee = $state<number | null>(null)
  let portee = $state<Portee>('operation')
  $effect(() => { if (ouverte !== null) return fermableParRetour(() => (ouverte = null)) })
  const jours = $derived(parJour(detail.operations))
  const sous = $derived([part !== null ? `${pourcent(part)} des dépenses` : '', moyenne !== null ? `moyenne habituelle ${eurosRonds(moyenne)}` : ''].filter(Boolean).join(' · '))
  const fond = (o: Operation) => `color-mix(in srgb, ${couleur(o.category ?? 'a_confirmer')} 28%, var(--surface))`

  function ouvrir(o: Operation) {
    ouverte = ouverte === o.id ? null : o.id
    portee = 'operation'
  }

  async function choisir(o: Operation, cle: CleCategorie) {
    essayee = o.id
    if (await onreclasser(o, cle, o.merchant_id === null ? 'operation' : portee)) ouverte = null
  }
</script>

<header class="tir-tete">
  <a class="tir-ib" href={retour ?? hrefMois(detail.period.id)} data-retour={hrefs.tirelire()} aria-label="Retour au mois"><Icon name="gauche" size={20} /></a>
  <span class="tir-note" style:font-size="15px">{titreDe(detail.period)}</span>
</header>

<div class="tir-corps tir-etroit" style:padding="0" style:flex="1">
  <section style:padding="12px 24px 20px" style:display="flex" style:flex-direction="column" style:gap="4px">
    <h1 class="tir-titre">{detail.category.name}</h1>
    <p class="tir-gros">{eurosRonds(detail.total)}</p>
    {#if sous}<p class="tir-texte">{sous}</p>{/if}
  </section>

  <section class="tir-feuille" aria-label="Opérations">
    {#each jours as j (j.jour)}
      <h2 class="tir-jour">{jourDeSemaine(j.jour)}</h2>
      {#each j.operations as o (o.id)}
        {@const nom = titreOperation(o)}
        <button class="tir-op" aria-expanded={ouverte === o.id} onclick={() => ouvrir(o)}>
          <span class="tir-op-initiale" style:background={fond(o)} aria-hidden="true">{initiale(nom)}</span>
          <span class="tir-op-texte"><span class="tir-op-nom">{nom}</span><span class="tir-op-info">{o.category_source === 'manuelle' ? 'confirmé par toi' : o.merchant?.trim() || o.label}</span></span>
          <span class="tir-op-montant" class:tir-credit={o.direction === 'credit'}>{montant(o.amount, o.direction)}</span>
        </button>
        {#if ouverte === o.id}
          <div class="tir-reclasser">
            <p class="tir-fort">Changer la catégorie</p>
            {#if o.merchant_id !== null}
              <div class="tir-portee" role="radiogroup" aria-label="Portée">
                <label><input type="radio" name="portee-{o.id}" value="operation" bind:group={portee} />Cette opération seulement</label>
                <label><input type="radio" name="portee-{o.id}" value="merchant" bind:group={portee} />Tout {o.merchant_name ? `« ${o.merchant_name} »` : 'ce commerçant'}</label>
              </div>
            {/if}
            <TirelireChoix {categories} choisi={o.category} {occupe} libelle="Nouvelle catégorie" onchoisir={(cle) => void choisir(o, cle)} />
            {#if erreur && essayee === o.id}<p class="tir-alerte" role="alert" {@attach (n) => n.scrollIntoView({ block: 'nearest' })}><Icon name="alerte" size={18} />{erreur}</p>{/if}
          </div>
        {/if}
      {/each}
    {:else}
      <p class="tir-note" style:padding="16px 8px">Aucune opération sur cette période.</p>
    {/each}
    {#if jours.length}<p class="tir-note" style:margin="16px 8px">Une opération mal classée ? Touche-la pour changer sa catégorie, pour elle seule ou pour tout le commerçant.</p>{/if}
  </section>
</div>
