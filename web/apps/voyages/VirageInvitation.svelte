<script lang="ts">
  import { onMount } from 'svelte'
  import CodeQr from '../../socle/components/CodeQr.svelte'
  import { escaleOn, voyagesApi } from './api'

  const android = /Android/.test(navigator.userAgent)
  let url = $state('')

  onMount(async () => {
    if (!escaleOn()) return
    try { url = (await voyagesApi.invitationVirage()).url ?? '' } catch { url = '' }
  })
</script>

{#if url}
  <section class="p-section">
    <h3 class="p-sec">Virage</h3>
    <div class="p-carte p-carte-pleine">
      <p class="v-note">Le GPS de plbls.fr, sur téléphone Android et dans Android Auto. L’installation passe par le Play Store, avec un compte Google inscrit comme testeur.</p>
      {#if !android}
        <CodeQr texte={url} label="QR code de l’invitation à installer Virage" />
        <p class="v-note">Scanne ce code avec ton téléphone Android, puis accepte l’invitation.</p>
      {/if}
      <a class="plbls-button plbls-button--compact plbls-button--contour" href={url} target="_blank" rel="noopener noreferrer">{android ? 'Installer Virage' : 'Ouvrir l’invitation'}</a>
    </div>
  </section>
{/if}
