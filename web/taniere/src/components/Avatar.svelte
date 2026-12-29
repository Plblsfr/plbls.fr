<script lang="ts">
  import { initials } from '$plbls/lib/format'
  import { teinte } from '../lib/acces.svelte'

  let { nom, cle = nom, taille = '' }: { nom: string; cle?: string; taille?: 'sm' | 'lg' | '' } = $props()
</script>

<span class="plbls-avatar av av-c{teinte(cle)} {taille ? `plbls-avatar--${taille}` : ''}" data-initiales={initials(nom)} aria-hidden="true"></span>
