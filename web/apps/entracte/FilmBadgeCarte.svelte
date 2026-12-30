<script lang="ts">
  import { Modal, Interrupteur } from '@plbls/ui-svelte'
  import { notify } from '../../socle/lib/ui'
  import { messagerie } from '../../socle/messagerie'
  import { offre } from '../../socle/registre'
  import FilmBadgeAnimee from './FilmBadgeAnimee.svelte'
  import FilmBadgeEnvoi from './FilmBadgeEnvoi.svelte'
  import { cleBadge, etiquetteBadge, type FilmBadge } from './badges'

  let { badge, onclose }: { badge: FilmBadge; onclose: () => void } = $props()

  let envoi = $state(false)

  const cle = $derived(cleBadge(badge))
  const profil = offre('profil')?.profil
  const montre = $derived(profil?.montre(cle))

  $effect(() => profil?.charger())

  async function surProfil(champ: HTMLInputElement) {
    envoi = true
    try {
      await profil!.montrer(cle, champ.checked)
    } catch (e) {
      champ.checked = !champ.checked
      notify.error(e, 'Le réglage n’a pas pu être enregistré')
    } finally {
      envoi = false
    }
  }
</script>

<Modal title={etiquetteBadge(badge)} {onclose}>
  <div class="film-badge-carte">
    <FilmBadgeAnimee {badge} />
    {#if messagerie()?.ouverte()}
      <section class="film-badge-section" aria-label="Envoyer le badge">
        <h3 class="v-titre film-badge-h">Envoyer dans une conversation</h3>
        <FilmBadgeEnvoi {badge} onsent={onclose} />
      </section>
    {/if}
    {#if montre !== undefined}
      <Interrupteur class="film-badge-profil" texteAvant role="switch" checked={montre} disabled={envoi} onchange={(_, champ) => void surProfil(champ)}>Afficher sur mon profil</Interrupteur>
      <p class="v-note">Visible seulement par les personnes qui peuvent ouvrir ton profil et qui ont accès à Entracte.</p>
    {/if}
  </div>
</Modal>

<style>
  .film-badge-carte { display: flex; flex-direction: column; gap: 14px; align-items: stretch; }
  .film-badge-carte > :global(.film-badge-anim) { margin: 0 auto; }
  .film-badge-section { display: flex; flex-direction: column; gap: 8px; }
  .film-badge-h { margin: 0; font-size: 15px; }
</style>
