<script lang="ts">
  import { ChoixPersonne, Icon } from '@plbls/ui-svelte'
  import type { ComponentProps } from 'svelte'
  import { onMount } from 'svelte'
  import type { Destinataire } from '../lib/destinataires'
  import { app } from '../lib/store.svelte'
  import Avatar from './Avatar.svelte'

  type Props = Omit<ComponentProps<typeof ChoixPersonne<Destinataire>>, 'photo'>
  let { choix = $bindable([]), recherche = $bindable(''), element = $bindable(), introuvable = 'Personne de ce nom dans tes serveurs.', ...reste }: Props = $props()

  onMount(() => { for (const s of app.servers) if (!app.details[s.id]) void app.loadServer(s.id).catch(() => {}) })
</script>

{#snippet photo(d: Destinataire)}
  {#if d.personne}<Avatar pseudo={d.nom} userId={d.personne} serverId={d.serveur} size="sm" status={app.presenceOf(d.personne)} />
  {:else if d.cle.startsWith('c:')}<span class="cd-salon" aria-hidden="true"><Icon name="hash" size={16} /></span>
  {:else}<Avatar pseudo={d.nom} size="sm" />{/if}
{/snippet}

<ChoixPersonne {...reste} {introuvable} {photo} bind:choix bind:recherche bind:element />

<style>
  .cd-salon { display: inline-grid; flex: none; place-items: center; width: 28px; height: 28px; border-radius: 50%; background: var(--papier-3); color: var(--gris); }
</style>
