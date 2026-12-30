<script lang="ts">
  import { hrefTirelire } from './vues'
  import { pluriel } from './formats'

  let { questions = 0 }: { questions?: number | null } = $props()
</script>

{#if questions}
  <a class="plbls-button" href={hrefTirelire('questions')}>Classer {pluriel(questions, 'dépense', 'dépenses')}</a>
{:else}
  <a class="plbls-button" href={hrefTirelire()}>Voir mon mois</a>
{/if}
