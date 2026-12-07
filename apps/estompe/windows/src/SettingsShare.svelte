<script lang="ts">
  import { Interrupteur } from '@plbls/ui-svelte'
  import { prefs } from '../../../../web/estompe/src/lib/prefs.svelte'
</script>

<Interrupteur bind:checked={prefs.shareActivity} onchange={() => prefs.save()}>Afficher le jeu en cours aux autres (toi seul le vois sinon)</Interrupteur>
