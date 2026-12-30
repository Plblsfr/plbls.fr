<script lang="ts">
  import { offre, type BadgeRef } from '../../socle/registre'

  let { badge }: { badge: BadgeRef } = $props()
  const Ligne = offre('badges')?.badges.Ligne
</script>

{#if Ligne}<Ligne {badge} />{/if}
