<script lang="ts">
  import { Bouton, confirmer, fermableParRetour } from '@plbls/ui-svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import DrawEnd from './DrawEnd.svelte'
  import DrawLobby from './DrawLobby.svelte'
  import DrawPlay from './DrawPlay.svelte'
  import { draw, quitterPartie } from './draw.svelte'

  let { channelId, serverId }: { channelId: string; serverId: string } = $props()

  const g = $derived(draw.games[channelId])
  const enJeu = $derived(!!g && g.state.phase !== 'lobby' && g.state.phase !== 'ended')

  $effect(() => fermableParRetour(() => void quitterPartie(channelId)))

  async function arreter() {
    if (enJeu && !(await confirmer({ titre: 'Arrêter la partie', message: 'La partie s’arrête pour tout le monde et les points sont perdus.', action: 'Arrêter la partie', destructif: true }))) return
    void api.drawStop(channelId).catch((e) => notify.error(e, 'Impossible d’arrêter la partie'))
  }
</script>

{#if g}
  <div class="d2g" class:enjeu={enJeu}>
    <div class="sorties">
      <Bouton variante="contour" compact icone="gauche" title="Quitter la partie (Échap)" onclick={() => void quitterPartie(channelId)}>Quitter la partie</Bouton>
      {#if g.state.host === app.meId}<Bouton variante="discret" compact onclick={() => void arreter()}>Arrêter pour tous</Bouton>{/if}
    </div>
    {#if g.state.phase === 'lobby'}<DrawLobby {channelId} {serverId} />
    {:else if g.state.phase === 'ended'}<DrawEnd {channelId} />
    {:else}<DrawPlay {channelId} />{/if}
  </div>
{/if}

<style>
  .d2g { container: dessin / inline-size; display: flex; flex-direction: column; min-height: 0; overflow: auto; background: var(--surface); border-radius: var(--r-xl); box-shadow: var(--o1); }
  .sorties { display: flex; flex: none; justify-content: space-between; gap: 8px; padding: 10px 12px 0; }
  .d2g.enjeu { overflow: hidden; }
  .d2g.enjeu > :global(.play) { flex: 1; }
  @media (pointer: coarse) { .sorties :global(.plbls-button) { min-height: 44px; } }
  @media (max-width: 760px) {
    .sorties { padding: 6px 8px 0; }
    .d2g:has(:global(.chat input:focus)) .sorties { display: none; }
  }
</style>
