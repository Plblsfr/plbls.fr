<script lang="ts">
  import { hrefs } from '../../lib/route.svelte'
  import { pluriel } from './formats'

  let { questions = 0 }: { questions?: number | null } = $props()
</script>

{#if questions}
  <a class="plbls-button" href={hrefs.tirelire('questions')}>Classer {pluriel(questions, 'dépense', 'dépenses')}</a>
{:else}
  <a class="plbls-button" href={hrefs.tirelire()}>Voir mon mois</a>
{/if}
