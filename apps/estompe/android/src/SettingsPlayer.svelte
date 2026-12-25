<script lang="ts">
  import { Interrupteur } from '@plbls/ui-svelte'
  import { prefs } from '../../../../web/estompe/src/lib/prefs.svelte'
</script>

<Interrupteur bind:checked={prefs.floatingPlayer} onchange={() => prefs.save()}>Lecteur flottant quand je quitte l'application (Regarder ensemble, Écouter ensemble, écoute seul)</Interrupteur>
