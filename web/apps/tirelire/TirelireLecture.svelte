<script lang="ts">
  import { Alerte, Bouton, Loader } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { premiereLecture } from './banque'
  import { pluriel } from './formats'
  import { tirelire } from './tirelire.svelte'
  import TirelireSuite from './TirelireSuite.svelte'

  const liaisons = $derived(tirelire.liaisons?.links ?? [])
  const etat = $derived(premiereLecture(liaisons))
  const lues = $derived(liaisons.reduce((n, l) => n + l.accounts.reduce((m, c) => m + c.operations, 0), 0))
  const ratee = $derived(liaisons.find((l) => !l.synced_at && l.error))

  $effect(() => { if (etat === 'en_cours') untrack(() => void tirelire.surveiller()) })
</script>

{#if etat === 'en_cours'}
  <div class="tir-lecture" role="status"><Loader text="Tirelire lit tes opérations, encore quelques secondes." /></div>
{:else if etat === 'ratee' && ratee}
  <Alerte ton="attention">Ta banque n’a pas répondu. Tirelire réessaie toute seule dans six heures au plus.
    {#snippet action()}<Bouton variante="contour" compact occupe={tirelire.synchro === ratee.id} onclick={() => void tirelire.synchroniser(ratee.id)}>Réessayer</Bouton>{/snippet}
  </Alerte>
{:else if etat === 'prete'}
  <div class="tir-lecture" role="status">
    <p class="tir-fort">{lues ? `C’est prêt : ${pluriel(lues, 'opération', 'opérations')}.` : 'Ta banque n’a encore aucune opération à montrer. Tirelire revient voir toutes les six heures.'}</p>
    {#if lues}<TirelireSuite questions={tirelire.compteQuestions} />{/if}
  </div>
{/if}
