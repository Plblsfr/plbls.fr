<script lang="ts">
  import { platform, platformReady } from '../../lib/platform'
  import { notify } from '../../lib/ui'
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import Modal from '../../components/Modal.svelte'
  import { fullTitle, type FilmItem } from './films'
  import { absolue, extension, ouvrirLien, taille, telechargementsApi, type LienTelechargement } from './telechargements'

  let { item, compact = false }: { item: FilmItem; compact?: boolean } = $props()

  let ouvert = $state(false)
  let lien = $state<LienTelechargement | null>(null)
  let envoi = $state(false)

  async function ouvrir() {
    ouvert = true
    lien = null
    try {
      lien = await telechargementsApi.lien(item.id)
    } catch (e) { notify.error(e, 'Ce titre est indisponible'); ouvert = false }
  }

  async function lancer() {
    if (!lien) return
    envoi = true
    try {
      const url = absolue(lien.url)
      if (platformReady() && platform.telecharger) {
        const refus = await platform.telecharger(url, lien.name)
        if (refus) { notify.fail(refus); return }
        notify.ok('Téléchargement lancé, suivi dans les notifications')
      } else ouvrirLien(url, lien.name)
      ouvert = false
    } catch (e) { notify.error(e, 'Le téléchargement n’a pas pu commencer') } finally { envoi = false }
  }
</script>

{#if compact}
  <button class="watch-btn film-dl-mini" onclick={ouvrir} aria-label="Télécharger : {fullTitle(item)}" title="Télécharger">
    <Icon name="telecharge" size={16} />
  </button>
{:else}
  <button class="plbls-button film-btn-clair" onclick={ouvrir}><Icon name="telecharge" size={18} /> Télécharger</button>
{/if}

{#if ouvert}
  <Modal title={`Télécharger « ${fullTitle(item)} »`} onclose={() => (ouvert = false)}>
    <div class="film-dl">
      {#if !lien}
        <Loader />
      {:else}
        <p class="film-dl-fichier"><span class="v-mono">{lien.name}</span></p>
        <p>{[extension(lien.name), taille(lien.size)].filter(Boolean).join(' · ')}</p>
        <p class="v-note">Le fichier original, tel qu’il est sur le serveur : même format, mêmes pistes audio et sous-titres intégrés, sans conversion. Il s’enregistre dans le dossier de téléchargements de l’appareil. Pour le lire, utilise un lecteur qui accepte ce format, comme VLC ou mpv.</p>
        <div class="film-dl-actions">
          <button class="plbls-button plbls-button--contour" onclick={() => (ouvert = false)}>Annuler</button>
          <button class="plbls-button" disabled={envoi} onclick={lancer}><Icon name="telecharge" size={16} /> Télécharger</button>
        </div>
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .film-dl { display: flex; flex-direction: column; gap: var(--espace-3); }
  .film-dl p { margin: 0; }
  .film-dl-fichier { overflow-wrap: anywhere; }
  .film-dl-actions { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: var(--espace-2); }
  .film-dl-mini { display: inline-flex; align-items: center; gap: 4px; }
</style>
