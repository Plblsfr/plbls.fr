<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { activerNotifications, aProposer, reporterNotifications } from '../blocks/notifications/push'
  import { platform } from '../lib/platform'
  import { notify } from '../lib/ui'

  const aide = platform.notifications.hint?.()

  async function activer() {
    if (!(await activerNotifications())) notify.info('Pas de notifications pour l\'instant. Tu peux changer d\'avis dans Paramètres, Notifications.')
  }
</script>

{#if aProposer()}
  <Alerte icone="cloche" class="demande-notifs" titre="Recevoir une notification quand on t'écrit&nbsp;?">
    {aide || 'Pour ne pas rater un message quand Plbls est fermé.'}
    {#snippet action()}
      {#if !aide}<Bouton compact onclick={activer}>Activer</Bouton>{/if}
      <Bouton variante="lien" compact onclick={reporterNotifications}>Plus tard</Bouton>
    {/snippet}
  </Alerte>
{/if}

<style>
  :global(.demande-notifs) { flex-wrap: wrap; }
  :global(.demande-notifs .alerte-corps) { flex-basis: 260px; }
  :global(.demande-notifs .alerte-action) { gap: 12px; }
</style>
