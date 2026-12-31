<script lang="ts">
  import { appareil, installeur, isStandalone, OUVERTURE_LINUX, OUVERTURE_MAC } from '../../../socle/navigateur/browser'

  const ou = isStandalone() ? '' : appareil()
</script>

{#if ou}
  <div class="telecharger">
    {#if ou === 'android'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Estompe.apk')} download>Télécharger l'application Android</a>
    {:else if ou === 'windows'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Estompe-setup.exe')} download>Télécharger l'application Windows</a>
    {:else if ou === 'mac'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Estompe.dmg')} download>Télécharger l'application Mac (essai)</a>
      <p>{OUVERTURE_MAC}</p>
    {:else if ou === 'linux'}
      <a class="plbls-button plbls-button--discret plbls-button--block" href={installeur('Plbls.AppImage')} download>Télécharger l'application Linux</a>
      <p>{OUVERTURE_LINUX}</p>
    {:else}
      <p>Ajoute Plbls à ton écran d'accueil : touche Partager, puis « Sur l'écran d'accueil ».</p>
    {/if}
  </div>
{/if}

<style>
  p { margin: 0; color: var(--encre-2); font-size: 14px; line-height: 1.5; }
</style>
