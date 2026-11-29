<script lang="ts">
  import { onMount } from 'svelte'

  let maximisee = $state(false)

  const fenetre = async () => (await import('@tauri-apps/api/window')).getCurrentWindow()

  async function majEtat() {
    maximisee = await (await fenetre()).isMaximized().catch(() => maximisee)
  }

  onMount(() => {
    document.documentElement.dataset.cadre = 'sans-cadre'
    void majEtat()
    let retire: (() => void) | undefined
    void fenetre().then((f) => f.onResized(() => void majEtat())).then((r) => (retire = r))
    return () => {
      delete document.documentElement.dataset.cadre
      retire?.()
    }
  })
</script>

<div class="barre-fenetre" data-tauri-drag-region>
  <button type="button" class="barre-fenetre-bouton" aria-label="Réduire" title="Réduire" onclick={async () => (await fenetre()).minimize()}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 5h8" /></svg>
  </button>
  <button type="button" class="barre-fenetre-bouton" aria-label={maximisee ? 'Restaurer' : 'Agrandir'} title={maximisee ? 'Restaurer' : 'Agrandir'} onclick={async () => (await fenetre()).toggleMaximize()}>
    {#if maximisee}
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.5 1.5h6v6h-6z M1.5 3.5v5h5" /></svg>
    {:else}
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5h7v7h-7z" /></svg>
    {/if}
  </button>
  <button type="button" class="barre-fenetre-bouton fermer" aria-label="Fermer" title="Fermer" onclick={async () => (await fenetre()).close()}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5l7 7m0-7l-7 7" /></svg>
  </button>
</div>

<style>
  :global(html[data-cadre='sans-cadre'] #app) { box-sizing: border-box; padding-top: 32px; }
  .barre-fenetre { position: fixed; top: 0; left: 0; right: 0; z-index: var(--z-barre); height: 32px; display: flex; justify-content: flex-end; align-items: stretch; user-select: none; -webkit-user-select: none; }
  .barre-fenetre-bouton { width: 46px; display: grid; place-items: center; border: 0; padding: 0; background: transparent; color: var(--encre); cursor: default; }
  .barre-fenetre-bouton:hover { background: color-mix(in srgb, var(--encre) 10%, transparent); }
  .barre-fenetre-bouton:focus-visible { outline: 2px solid var(--encre); outline-offset: -2px; }
  .barre-fenetre-bouton.fermer:hover { background: #c42b1c; color: #fff; }
  .barre-fenetre-bouton svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1; }
</style>
