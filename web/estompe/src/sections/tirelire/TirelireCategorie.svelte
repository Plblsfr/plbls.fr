<script lang="ts">
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import type { Categorie, CleCategorie, DetailCategorie, Operation, Portee } from './api'
  import { precision, texteMoyenne, titreDe, type Moyennee } from './calculs'
  import { eurosRonds, jourDeSemaine, pourcent } from './formats'
  import TirelireOperations from './TirelireOperations.svelte'
  import { hrefMois } from './vues'

  let { detail, part = null, moyenne = null, categories = null, occupe = false, erreur = '', onreclasser }: {
    detail: DetailCategorie; part?: number | null; moyenne?: Moyennee | null; categories?: Categorie[] | null; occupe?: boolean; erreur?: string
    onreclasser: (o: Operation, cle: CleCategorie, portee: Portee) => Promise<boolean>
  } = $props()

  const sous = $derived([part !== null ? `${pourcent(part)} des dépenses` : '', moyenne !== null ? `${texteMoyenne(moyenne.mois)} : ${eurosRonds(moyenne.montant)}` : ''].filter(Boolean).join(' · '))

  completerEntete(() => ({ titre: detail.category.name, detail: titreDe(detail.period), retour: { label: 'Retour au mois', href: hrefMois(detail.period.id), vers: hrefs.tirelire() } }))
</script>

<div class="tir-corps tir-etroit" style:padding="0" style:flex="1">
  <section style:padding="12px 24px 20px" style:display="flex" style:flex-direction="column" style:gap="4px">
    <p class="tir-gros">{eurosRonds(detail.total)}</p>
    {#if sous}<p class="tir-texte">{sous}</p>{/if}
  </section>

  <section class="tir-feuille" aria-label="Opérations">
    <TirelireOperations operations={detail.operations} jour={jourDeSemaine} precisionDe={precision} {categories} {occupe} {erreur} {onreclasser} />
    {#if detail.operations.length}
      <p class="tir-note" style:margin="16px 8px">Une dépense mal rangée ? Touche-la pour changer sa catégorie, pour elle seule ou pour tout le commerçant.</p>
    {:else}
      <p class="tir-note" style:padding="16px 8px">Aucune dépense sur cette période.</p>
    {/if}
  </section>
</div>
