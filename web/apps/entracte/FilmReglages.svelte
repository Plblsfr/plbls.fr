<script lang="ts">
  import { Bouton, Interrupteur } from '@plbls/ui-svelte'
  import { duCompte, lireServeur, serveurLibre } from '../../socle/lecture/serveur'
  import { platform } from '../../socle/lib/platform'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import BoutonPrevenir from './BoutonPrevenir.svelte'
  import { entracte } from './entracte.svelte'
  import { TMDB_ATTRIBUTION } from './entracte'
  import { AUDIO_PREFS, BUFFER_PREFS, playPrefs, savePlayPrefs, SUBTITLE_PREFS, type PlayPrefs } from './films'

  const store = () => { try { return localStorage } catch { return null } }
  let prefs = $state(playPrefs(store()))
  const serveur = serveurLibre ? lireServeur() : null
  let quitte = $state(false)
  const reseauConnu = (platform.network?.kind() ?? 'unknown') !== 'unknown'
  const droits = $derived(entracte.moi?.permissions)

  function regler(change: Partial<PlayPrefs>) {
    prefs = { ...prefs, ...change }
    savePlayPrefs(store(), change)
  }
</script>

<div class="film-page" use:garderPlace>
  <section class="film-reglages">
    <h2 class="v-titre">Lecture sur cet appareil</h2>
    <label class="plbls-field"><span>Langue audio</span>
      <select class="plbls-select" value={prefs.audio} onchange={(e) => regler({ audio: e.currentTarget.value as PlayPrefs['audio'] })}>
        {#each AUDIO_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
      </select>
    </label>
    <label class="plbls-field"><span>Sous-titres</span>
      <select class="plbls-select" value={prefs.subtitles} onchange={(e) => regler({ subtitles: e.currentTarget.value as PlayPrefs['subtitles'] })}>
        {#each SUBTITLE_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
      </select>
    </label>
    <label class="plbls-field"><span>Garder la suite du film en mémoire</span>
      <select class="plbls-select" value={prefs.buffer} onchange={(e) => regler({ buffer: e.currentTarget.value as PlayPrefs['buffer'] })}>
        {#each BUFFER_PREFS as [v, nom] (v)}<option value={v}>{nom}</option>{/each}
      </select>
    </label>
    <p class="v-note">Plus la mémoire est longue, mieux la lecture résiste à une coupure. Certains films gardent le réglage normal.</p>
    {#if reseauConnu}
      <Interrupteur checked={prefs.wifiOnly} onchange={(on) => regler({ wifiOnly: on })}>Garder plus en mémoire en Wi-Fi seulement</Interrupteur>
    {/if}
    <Interrupteur checked={prefs.autoNext} onchange={(on) => regler({ autoNext: on })}>Enchaîner les épisodes</Interrupteur>
  </section>

  {#if droits?.request || droits?.admin}
    <section class="film-reglages">
      <h2 class="v-titre">Demandes</h2>
      {#if entracte.push === 'off'}<BoutonPrevenir class="film-reglages-bouton" />
      {:else}<p class="v-note">{entracte.push === 'on' ? 'Tu es prévenu sur cet appareil.' : `${serveur && !duCompte(serveur.url) ? 'Ce serveur ne peut pas envoyer' : 'Cet appareil ne sait pas recevoir'} de notifications : suis tes demandes dans « Mes demandes ».`}</p>{/if}
    </section>
  {/if}

  {#if serveur}
    <section class="film-reglages">
      <h2 class="v-titre">Serveur</h2>
      <p class="v-note adresse">{serveur.url}</p>
      <Bouton variante="contour" compact class="film-reglages-bouton" occupe={quitte} onclick={() => { quitte = true; void entracte.quitterServeur() }}>Changer de serveur</Bouton>
    </section>
  {/if}

  <section class="film-reglages">
    <h2 class="v-titre">À propos</h2>
    <p class="v-note">L’administrateur voit ce que tu regardes : le titre et ton nom.</p>
    <p class="v-note">{TMDB_ATTRIBUTION}</p>
  </section>
</div>

<style>
  .film-reglages { display: flex; flex-direction: column; align-items: stretch; gap: var(--espace-3); max-width: 520px; }
  .film-reglages h2 { margin: 0; font-size: 20px; }
  .film-reglages p { margin: 0; }
  .adresse { overflow-wrap: anywhere; }
  .film-reglages :global(.film-reglages-bouton) { align-self: flex-start; }
</style>
