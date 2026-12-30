<script lang="ts">
  import { Attente, EtatVide } from '@plbls/ui-svelte'
  import type { RechercheVive } from '../../socle/lib/recherche.svelte'
  import type { Operation } from './api'
  import { nomDe, precision } from './calculs'
  import { dateCourte, pluriel } from './formats'
  import { tirelire } from './tirelire.svelte'
  import TirelireOperations from './TirelireOperations.svelte'

  let { q, vive }: { q: string; vive: RechercheVive<Operation> } = $props()

  const info = (o: Operation) => [nomDe(o.category, tirelire.categories), precision(o)].filter(Boolean).join(' · ')
</script>

<div class="tir-corps tir-etroit" style:padding-top="12px">
  {#if vive.resultats === null}
    <Attente texte="Recherche…" erreur={vive.erreur} reessayer={() => vive.lancer(q)} />
  {:else if !vive.resultats.length}
    <EtatVide icone="cherche" titre="Aucune dépense trouvée" texte="Essaie avec le nom du commerçant, ou un bout de ce nom." />
  {:else}
    <p class="tir-note" role="status">{vive.resultats.length < 50 ? pluriel(vive.resultats.length, 'résultat', 'résultats') : 'Les 50 résultats les plus récents'}</p>
    <section class="tir-feuille" aria-label="Dépenses trouvées">
      <TirelireOperations operations={vive.resultats} jour={dateCourte} precisionDe={info} categories={tirelire.categories} occupe={tirelire.occupe} erreur={tirelire.erreurReponse}
        onreclasser={(o, c, p) => tirelire.reclasser(o, c, p)} />
    </section>
  {/if}
</div>
