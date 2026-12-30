<script lang="ts">
  import GrenierAdmin from '../sections/grenier/GrenierAdmin.svelte'
  import Serveurs from '../sections/serveur/Serveurs.svelte'
  import VigieAdmin from '../sections/vigie/VigieAdmin.svelte'

  let { onglet }: { onglet: string } = $props()
</script>

<div class="ad-page">{#if onglet === 'surveillances'}<VigieAdmin />{:else if onglet === 'serveur'}<Serveurs />{:else}<GrenierAdmin />{/if}</div>
