<script lang="ts">
  import ChoisirServeur from './ChoisirServeur.svelte'
  import { entracte } from './entracte.svelte'
  import FilmsSpace from './FilmsSpace.svelte'

  let { section, id }: { section?: string; id?: string } = $props()
</script>

{#if entracte.moi}<FilmsSpace {section} {id} />{:else}<ChoisirServeur />{/if}
