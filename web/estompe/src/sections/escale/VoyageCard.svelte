<script lang="ts">
  import { hrefs } from '../../lib/route.svelte'
  import { voyagesApi, type VoyagePartage } from './api'
  import CarteVoyage from './CarteVoyage.svelte'

  let { id, message }: { id: string; message: string } = $props()

  let voyage = $state.raw<VoyagePartage | null>(null)

  $effect(() => {
    const cle = `${id}:${message}`
    voyage = null
    voyagesApi.partage(id, message).then((v) => { if (`${id}:${message}` === cle) voyage = v }, () => { voyage = null })
  })
</script>

{#if voyage}<CarteVoyage {voyage} href={hrefs.voyages('partage', id, undefined, `m=${encodeURIComponent(message)}`)} />{/if}
