<script lang="ts">
  import { notify } from '$socle/lib/ui'
  import AdminReports from '../sections/signalements/AdminReports.svelte'
</script>

<div class="ad-page"><AdminReports fail={(e) => notify.error(e, 'L’action n’a pas abouti. Réessaie.')} /></div>
