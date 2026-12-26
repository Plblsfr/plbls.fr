<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'

  let { onabandonner }: { onabandonner: () => void } = $props()
</script>

<Alerte icone={false}>Brouillon repris : ce que tu avais écrit est là.{#snippet action()}<Bouton variante="lien" compact onclick={onabandonner}>Abandonner</Bouton>{/snippet}</Alerte>
