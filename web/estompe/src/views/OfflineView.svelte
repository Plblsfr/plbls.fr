<script lang="ts">
  import Icon from '../components/Icon.svelte'
  import { app } from '../lib/store.svelte'
  import { router } from '../lib/route.svelte'
  import FilmDownloads from '../sections/entracte/FilmDownloads.svelte'
  import FilmOffline from '../sections/entracte/FilmOffline.svelte'

  const r = $derived(router.current)
  const lecture = $derived(r.name === 'films' && r.section === 'offline' && r.id ? r.id : null)
</script>

{#if lecture}
  {#key lecture}<FilmOffline id={lecture} />{/key}
{:else}
  <div class="hors-ligne">
    <header class="main-head film-head">
      <h1>Hors ligne</h1>
      <span class="grow"></span>
      <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => app.boot()}><Icon name="actualise" size={16} /> Se reconnecter</button>
    </header>
    <p class="v-note hors-ligne-note">Estompe n’arrive pas à joindre le serveur. Tes téléchargements restent lisibles ; ta progression sera envoyée à la reconnexion.</p>
    <FilmDownloads />
  </div>
{/if}

<style>
  .hors-ligne { min-height: 100dvh; display: flex; flex-direction: column; }
  .hors-ligne-note { padding: 0 var(--espace-4); }
</style>
