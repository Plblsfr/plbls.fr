<script lang="ts">
  import { onMount } from 'svelte'

  let { maximisee, reduire, agrandir, fermer }: { maximisee: boolean; reduire(): void; agrandir(): void; fermer(): void } = $props()

  onMount(() => {
    document.documentElement.dataset.cadre = 'sans-cadre'
    return () => { delete document.documentElement.dataset.cadre }
  })
</script>

<div class="barre-fenetre">
  <button type="button" class="barre-fenetre-bouton" aria-label="Réduire" title="Réduire" onclick={reduire}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1 5h8" /></svg>
  </button>
  <button type="button" class="barre-fenetre-bouton" aria-label={maximisee ? 'Restaurer' : 'Agrandir'} title={maximisee ? 'Restaurer' : 'Agrandir'} onclick={agrandir}>
    {#if maximisee}
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.5 1.5h6v6h-6z M1.5 3.5v5h5" /></svg>
    {:else}
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5h7v7h-7z" /></svg>
    {/if}
  </button>
  <button type="button" class="barre-fenetre-bouton fermer" aria-label="Fermer" title="Fermer" onclick={fermer}>
    <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 1.5l7 7m0-7l-7 7" /></svg>
  </button>
</div>

<style>
  :global(html[data-cadre='sans-cadre']) { --cadre-boutons: 120px; --cadre-h: 60px; }
  :global(html[data-cadre='sans-cadre'][data-density='compacte']) { --cadre-h: 52px; }
  :global(html[data-cadre='sans-cadre'] .main-head) { padding-right: calc(var(--espace-3) + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .entete) { padding-right: calc(var(--espace-6) + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .marge-tete) { padding-right: calc(var(--espace-2) + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .marge-tete .v-seg) { min-width: 0; }
  :global(html[data-cadre='sans-cadre'] .marge-tete .v-seg > button) { min-width: 0; padding: 0 8px; overflow: hidden; white-space: nowrap; }
  :global(html[data-cadre='sans-cadre'] .p-top) { padding-right: calc(16px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .lecteur.idle) { cursor: auto; }
  :global(html[data-cadre='sans-cadre'] .film-player .lecteur-haut) { padding-right: calc(14px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .lightbox-bar) { padding-right: calc(18px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .pel-vis-barre) { padding-right: calc(12px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .sab-story-tete) { padding-right: var(--cadre-boutons); }
  :global(html[data-cadre='sans-cadre'] .ssp-top) { padding-right: calc(16px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .espaces-barre) { padding-right: calc(12px + var(--cadre-boutons)); }
  :global(html[data-cadre='sans-cadre'] .conn-banner) { display: grid; place-items: center; box-sizing: border-box; min-height: 32px; padding: 0 var(--cadre-boutons); }
  :global(html[data-cadre='sans-cadre'] .app[data-espaces] :is(.main-head, .entete, .entete-bande, .marge-tete, .p-top, .p-nav-h, .ssp-top, .ssp-nav-h)) { --cadre-boutons: 0px; }
  :global(html[data-cadre='sans-cadre'] .main:has(> .conn-banner) :is(.main-head, .entete, .entete-bande, .p-top, .p-nav-h, .ssp-top, .ssp-nav-h)) { --cadre-boutons: 0px; }
  :global(html[data-cadre='sans-cadre'] .plbls-modal__fond) { padding-top: max(20px, var(--cadre-h)); }
  @media (max-width: 720px) {
    :global(html[data-cadre='sans-cadre'] .entete-bande) { padding-right: calc(var(--espace-2) + var(--cadre-boutons)); }
  }
  @media (max-width: 760px) {
    :global(html[data-cadre='sans-cadre'] .ssp-top) { padding-right: 12px; }
    :global(html[data-cadre='sans-cadre'] .ssp-nav-h) { padding-right: var(--cadre-boutons); }
  }
  @media (max-width: 700px) {
    :global(html[data-cadre='sans-cadre'] .p-nav-h) { padding-right: calc(12px + var(--cadre-boutons)); }
  }
  @media (min-width: 1200px) {
    :global(html[data-cadre='sans-cadre'] .app[data-marge='ouverte'] .main-head) { padding-right: var(--espace-3); }
    :global(html[data-cadre='sans-cadre'] .app[data-marge='ouverte'] .entete) { padding-right: var(--espace-6); }
  }
  .barre-fenetre { position: fixed; top: 0; right: 0; z-index: calc(var(--z-notification) - 1); height: var(--cadre-h); display: flex; align-items: stretch; user-select: none; -webkit-user-select: none; transition: opacity 0.3s ease; }
  :global(html:has(.app[data-espaces]):not(:has(.film-player, .lightbox, .pel-vis))) .barre-fenetre { height: 52px; --encre: var(--dock-texte); --gris: color-mix(in srgb, var(--dock-texte) 68%, var(--dock-fond)); }
  @media (max-width: 1199.98px) {
    :global(html:has(.app:not([data-espaces]) .conn-banner):not(:has(.film-player, .lightbox, .pel-vis))) .barre-fenetre { height: 32px; --encre: var(--creme); --gris: var(--creme); }
  }
  @media (min-width: 1200px) {
    :global(html:has(.app:not([data-espaces], [data-marge='ouverte']) .conn-banner):not(:has(.film-player, .lightbox, .pel-vis))) .barre-fenetre { height: 32px; --encre: var(--creme); --gris: var(--creme); }
  }
  :global(html:has(.film-player, .lightbox, .pel-vis)) .barre-fenetre { --encre: #f1ece6; --gris: #f1ece6; }
  :global(html:has(.film-player.idle)) .barre-fenetre { opacity: 0; pointer-events: none; }
  :global(html[data-theater]) .barre-fenetre:not(:hover, :focus-within) { opacity: 0; }
  :global(html:fullscreen) .barre-fenetre, :global(html:has(:fullscreen)) .barre-fenetre { display: none; }
  .barre-fenetre-bouton { width: 40px; display: grid; place-items: center; border: 0; padding: 0; background: transparent; color: var(--gris); cursor: default; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .barre-fenetre-bouton:hover { background: color-mix(in srgb, var(--encre) 8%, transparent); color: var(--encre); }
  .barre-fenetre-bouton:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .barre-fenetre-bouton.fermer:hover { background: #c42b1c; color: #fff; }
  .barre-fenetre-bouton svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1; }
</style>
