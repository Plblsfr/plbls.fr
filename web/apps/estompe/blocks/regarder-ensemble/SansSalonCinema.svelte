<script lang="ts">
  import { Bouton, EtatVide } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { shownName } from '../../lib/roles'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'

  let { servers, oncree }: { servers: string[]; oncree: (salon: { id: string; sid: string }) => void } = $props()

  const ici = $derived(servers.find((s) => app.details[s] && app.can(s, 'manage_channels')))
  const autre = $derived(servers.map((s) => app.details[s]).find(Boolean))
  const proprietaire = $derived(autre?.members.find((m) => m.id === autre.server.owner_id))
  let busy = $state(false)

  async function creer(sid: string) {
    const suite = oncree
    busy = true
    try {
      const salon = await api.createChannel(sid, { name: 'Ciné', kind: 'cinema' })
      app.handleEvent({ type: 'channel.created', data: { server_id: sid, channel: salon, after: '' } })
      suite({ id: salon.id, sid })
    } catch (e) { notify.error(e, 'Le salon n’a pas pu être créé'); busy = false }
  }
</script>

<EtatVide>Pour regarder à plusieurs, il faut un salon cinéma.{#if !ici && autre} Demande à {proprietaire ? shownName(proprietaire) : 'la personne'}, qui gère le serveur {autre.server.name}, d’en ajouter un.{:else if !autre} Rejoins un serveur qui en a un, ou crée le tien.{/if}
  {#snippet action()}
    {#if ici}<Bouton occupe={busy} disabled={busy} onclick={() => void creer(ici)}>Créer le salon Ciné dans {app.details[ici].server.name}</Bouton>{/if}
  {/snippet}
</EtatVide>
