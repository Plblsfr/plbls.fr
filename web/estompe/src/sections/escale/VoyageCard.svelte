<script lang="ts">
  import { hrefs } from '../../lib/route.svelte'
  import { voyagesApi, type VoyagePartage } from './api'
  import CarteVoyage from './CarteVoyage.svelte'
  import { resumeCarte } from './feuille'

  let { id, message, onintegre }: { id: string; message: string; onintegre?: (integre: boolean) => void } = $props()

  let voyage = $state.raw<VoyagePartage | null>(null)

  $effect(() => {
    const cle = `${id}:${message}`
    voyage = null
    voyagesApi.partage(id, message).then((v) => { if (`${id}:${message}` === cle) { voyage = v; onintegre?.(!!resumeCarte(v)) } }, () => { voyage = null; onintegre?.(false) })
  })
</script>

{#if voyage}<CarteVoyage {voyage} href={hrefs.voyages('partage', id, undefined, `m=${encodeURIComponent(message)}`)} />{/if}
