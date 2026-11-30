<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import type { Abonnements, Categorie } from './api'
  import { groupesAbonnements } from './calculs'
  import { eurosRonds, pluriel } from './formats'

  let { abonnements, categories = null, onmenu }: { abonnements: Abonnements; categories?: Categorie[] | null; onmenu?: () => void } = $props()

  const groupes = $derived(groupesAbonnements(abonnements.subscriptions, categories))
  const nombre = $derived(abonnements.subscriptions.length)
</script>

<header class="tir-tete-bloc" style:padding-bottom="20px">
  <div class="tir-tete-ligne">
    {#if onmenu}<button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>{/if}
    <h1 class="tir-titre">Abonnements</h1>
  </div>
  <p style:display="flex" style:align-items="baseline" style:gap="8px"><span class="tir-gros">{eurosRonds(abonnements.monthly_total)}</span><span class="tir-texte">par mois</span></p>
  <p class="tir-note" style:font-size="14px">{nombre ? `${pluriel(nombre, 'paiement régulier', 'paiements réguliers')}, soit ${eurosRonds(abonnements.monthly_total * 12)} par an` : 'Aucun paiement régulier détecté'}</p>
</header>

<div class="tir-corps tir-etroit" style:padding="0" style:flex="1">
  <section class="tir-feuille" aria-label="Paiements réguliers">
    {#each groupes as g (g.titre)}
      <h2 class="tir-etiquette tir-groupe">{g.titre}</h2>
      <ul aria-label={g.titre}>
        {#each g.lignes as l (l.id)}
          <li class="tir-abo">
            <span class="tir-op-texte"><span class="tir-op-nom">{l.nom}</span><span class="tir-op-info">{l.info}</span></span>
            <span class="tir-abo-droite"><span class="tir-fort">{l.montant}</span><span class="tir-note" style:font-size="12px">{l.cadence}</span></span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="tir-note" style:padding="16px 8px">Un paiement devient régulier après au moins 3 mois de suite (ou 2 années) au même commerçant, pour un montant proche.</p>
    {/each}
  </section>
</div>
