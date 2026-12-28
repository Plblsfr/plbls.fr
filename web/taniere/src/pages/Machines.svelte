<script lang="ts">
  import GrenierAdmin from '../sections/grenier/GrenierAdmin.svelte'
  import VigieAdmin from '../sections/vigie/VigieAdmin.svelte'

  let { onglet }: { onglet: string } = $props()
</script>

<div class="ad-page">{#if onglet === 'surveillances'}<VigieAdmin />{:else}<GrenierAdmin />{/if}</div>
