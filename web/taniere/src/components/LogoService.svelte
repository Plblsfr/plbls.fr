<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import livekit from '../assets/logos/livekit.svg'
  import photon from '../assets/logos/photon.png'
  import valhalla from '../assets/logos/valhalla.svg'
  import { logo } from '../lib/services'

  let { nom, size = 28 }: { nom: string; size?: number } = $props()
  const OFFICIELS: Record<string, string> = { livekit, photon, valhalla }
  const officiel = $derived(OFFICIELS[nom.toLowerCase()])
</script>

{#if officiel}<img src={officiel} width={size} height={size} alt="" draggable="false" />{:else}<Icon name={logo(nom)} {size} />{/if}

<style>
  img { object-fit: contain; }
</style>
