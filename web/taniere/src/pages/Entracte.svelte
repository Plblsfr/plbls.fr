<script lang="ts">
  import EntracteAdmin from '../sections/entracte/EntracteAdmin.svelte'
  import type { Lieu } from '../lib/route.svelte'

  let { onglet, ici }: { onglet: string; ici: Lieu } = $props()
</script>

<EntracteAdmin {onglet} id={ici.id} />
