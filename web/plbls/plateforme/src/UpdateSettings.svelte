<script lang="ts">
  import { appareil, installeur, OUVERTURE_LINUX, OUVERTURE_MAC } from '../../../socle/navigateur/browser'
</script>

{#if appareil() === 'android'}
  <p class="muted small">À installer à la main (autorise les applications inconnues) ; ensuite l’app propose elle-même les mises à jour.</p>
  <a class="plbls-button plbls-button--compact plbls-button--contour" href={installeur('Estompe.apk')} download>Télécharger pour Android</a>
{:else if appareil() === 'mac'}
  <p class="muted small">{OUVERTURE_MAC}</p>
  <a class="plbls-button plbls-button--compact plbls-button--contour" href={installeur('Estompe.dmg')} download>Télécharger pour Mac (essai)</a>
{:else if appareil() === 'linux'}
  <p class="muted small">{OUVERTURE_LINUX}</p>
  <a class="plbls-button plbls-button--compact plbls-button--contour" href={installeur('Plbls.AppImage')} download>Télécharger pour Linux</a>
{:else}
  <p class="muted small">Notifications du PC, icône près de l’heure et mises à jour automatiques.</p>
  <a class="plbls-button plbls-button--compact plbls-button--contour" href={installeur('Estompe-setup.exe')} download>Télécharger pour Windows</a>
{/if}
