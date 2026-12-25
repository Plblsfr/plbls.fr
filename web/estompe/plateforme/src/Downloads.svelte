<script lang="ts">
  import { appareil, installeur, isStandalone } from './browser'

  const ou = isStandalone() ? '' : appareil()
</script>

{#if ou}
  <div class="telecharger">
    {#if ou === 'android'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Estompe.apk')} download>Télécharger l'application Android</a>
    {:else if ou === 'windows'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Estompe-setup.exe')} download>Télécharger l'application Windows</a>
    {:else}
      <p>Ajoute Plbls à ton écran d'accueil : touche Partager, puis « Sur l'écran d'accueil ».</p>
    {/if}
  </div>
{/if}

<style>
  p { margin: 0; color: var(--encre-2); font-size: 14px; line-height: 1.5; }
</style>
