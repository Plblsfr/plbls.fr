<script lang="ts">
  import { avatars } from '$plbls/blocks/avatars/avatars.svelte'
  import { initials } from '$plbls/lib/format'
  import { teinte } from '../lib/acces.svelte'

  let { nom, userId = '', taille = '' }: { nom: string; userId?: string; taille?: 'sm' | 'lg' | '' } = $props()
  $effect(() => { if (userId) avatars.ensure(userId) })
  const src = $derived(userId ? avatars.src(userId) : '')
</script>

<span class="plbls-avatar av av-c{teinte(userId || nom)} {taille ? `plbls-avatar--${taille}` : ''}" data-initiales={src ? undefined : initials(nom)} aria-hidden="true">{#if src}<img class="av-img" {src} alt="" />{/if}</span>
