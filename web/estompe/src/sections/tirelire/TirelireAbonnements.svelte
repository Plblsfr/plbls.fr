<script lang="ts">
  import type { Abonnements, Categorie } from './api'
  import { abonnementsSeuls, groupesAbonnements } from './calculs'
  import { eurosRonds, pluriel } from './formats'

  let { abonnements, categories = null }: { abonnements: Abonnements; categories?: Categorie[] | null } = $props()

  const groupes = $derived(groupesAbonnements(abonnements.subscriptions, categories))
  const nombre = $derived(abonnements.subscriptions.length)
  const seuls = $derived(abonnementsSeuls(abonnements.subscriptions))
</script>

<header class="tir-intro" style:padding-bottom="20px">
  <p style:display="flex" style:align-items="baseline" style:gap="8px"><span class="tir-gros">{eurosRonds(abonnements.monthly_total)}</span><span class="tir-texte">par mois</span></p>
  {#if seuls}<p class="tir-texte">dont {eurosRonds(seuls)} d’abonnements</p>{/if}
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
      <p class="tir-note" style:padding="16px 8px">Un paiement devient régulier après au moins 3 mois de suite (ou 2 années) au même endroit, sans autres achats au milieu.</p>
    {/each}
  </section>
</div>
