<script lang="ts">
  import { Alerte, Interrupteur } from '@plbls/ui-svelte'
  import SaisieTouche from '../../../../web/estompe/src/components/SaisieTouche.svelte'
  import { prefs } from '../../../../web/estompe/src/lib/prefs.svelte'
  import { checkGlobalPtt, refusDe } from './ptt-global.svelte'
  import { OVERLAY_POS } from './overlay'
  import { invoke } from '../../crates/core/ts/tauri'

  let natifDisponible = $state(false)
  invoke<boolean>('overlay_natif_disponible').then((v) => (natifDisponible = v)).catch(() => {})

  function retenir(champ: 'overlayKey' | 'msgReplyKey' | 'msgOpenKey', touche: string) {
    prefs[champ] = touche
    prefs.save()
  }
</script>

<div class="row">
  <select class="plbls-select" aria-label="Quand afficher l'overlay des participants" bind:value={prefs.overlayWhen} onchange={() => prefs.save()}>
    <option value="games">Overlay : seulement sur les jeux</option><option value="always">Overlay : toujours</option><option value="never">Overlay : jamais</option>
  </select>
</div>
{#if prefs.overlayWhen !== 'never'}
  <div class="row">
    <div class="ov-screen" role="radiogroup" aria-label="Emplacement de l'overlay">
      {#each ['tl', 'tr', 'ml', 'mr', 'bl', 'br'] as const as pos (pos)}
        <button class="ov-pos ov-{pos}" class:on={prefs.overlayCorner === pos} role="radio" aria-checked={prefs.overlayCorner === pos} aria-label={OVERLAY_POS[pos]} title={OVERLAY_POS[pos]} onclick={() => { prefs.overlayCorner = pos; prefs.save() }}></button>
      {/each}
    </div>
    <select class="plbls-select" aria-label="Taille de l'overlay" bind:value={prefs.overlaySize} onchange={() => prefs.save()}>
      <option value="sm">Petit</option><option value="md">Moyen</option><option value="lg">Grand</option>
    </select>
    <select class="plbls-select" aria-label="Participants affichés" bind:value={prefs.overlayMode} onchange={() => prefs.save()}>
      <option value="all">Tous les participants</option><option value="speaking">Seulement ceux qui parlent</option>
    </select>
  </div>
  {#if natifDisponible}
    <Interrupteur bind:checked={prefs.overlayNatif} onchange={() => prefs.save()}>Overlay natif, sans webview (expérimental)</Interrupteur>
  {/if}
  <SaisieTouche label="Masquer / afficher" valeur={prefs.overlayKey} verifier={checkGlobalPtt} onchoisir={(t) => retenir('overlayKey', t)} />
  {#if refusDe(prefs.overlayKey)}<Alerte ton="attention">{refusDe(prefs.overlayKey)}</Alerte>{/if}
  <div class="row">
    <select class="plbls-select" aria-label="Messages affichés dans l'overlay" bind:value={prefs.msgOverlay} onchange={() => prefs.save()}>
      <option value="both">Messages : MP et mentions</option><option value="dm">Messages : MP seulement</option><option value="mention">Messages : mentions seulement</option><option value="off">Messages : rien</option>
    </select>
  </div>
  {#if prefs.msgOverlay !== 'off'}
    <div class="row">
      <label class="small">Durée d'affichage (s) <input class="plbls-input" type="number" min="2" max="60" bind:value={prefs.msgSeconds} onchange={() => { prefs.msgSeconds = Math.min(60, Math.max(2, Math.round(prefs.msgSeconds) || 8)); prefs.save() }} /></label>
    </div>
    <Interrupteur bind:checked={prefs.msgHide} onchange={() => prefs.save()}>Masquer le contenu des messages dans l'overlay (expéditeur seulement)</Interrupteur>
    {#each [['msgReplyKey', 'Répondre au dernier message'], ['msgOpenKey', 'Ouvrir la conversation']] as const as [field, label] (field)}
      <SaisieTouche {label} valeur={prefs[field]} verifier={checkGlobalPtt} onchoisir={(t) => retenir(field, t)} />
      {#if refusDe(prefs[field])}<Alerte ton="attention">{refusDe(prefs[field])}</Alerte>{/if}
    {/each}
    <p class="v-note">Les messages suivent tes réglages de notifications (niveaux, aperçu, ne pas déranger) et le mode de l'overlay ci-dessus. Les raccourcis ne sont actifs que pendant l'affichage d'un message.</p>
  {/if}
  <p class="v-note">Le mode « seulement sur les jeux » détecte une application plein écran sans bordure au premier plan ; le plein écran exclusif n'est pas pris en charge. Le raccourci fonctionne aussi en jeu.</p>
{/if}

<style>
  .ov-screen { position: relative; flex: none; width: 160px; aspect-ratio: 16 / 9; border-radius: var(--r-s); background: var(--papier-2); box-shadow: inset 0 0 0 1px var(--trait-fort); }
  .ov-pos { position: absolute; width: 28px; height: 18px; padding: 0; border: 0; border-radius: var(--r-xs); background: var(--trait-fort); cursor: pointer; transition: background var(--d) var(--sortie); }
  .ov-pos:hover { background: var(--gris-2); }
  .ov-pos.on { background: var(--encre); box-shadow: 0 0 0 2px var(--rose); }
  .ov-pos:focus-visible { outline: none; box-shadow: var(--anneau); }
  .ov-tl { top: 6px; left: 6px; }
  .ov-tr { top: 6px; right: 6px; }
  .ov-ml { top: 50%; left: 6px; translate: 0 -50%; }
  .ov-mr { top: 50%; right: 6px; translate: 0 -50%; }
  .ov-bl { bottom: 6px; left: 6px; }
  .ov-br { bottom: 6px; right: 6px; }
  @media (pointer: coarse) {
    .ov-screen { width: 240px; }
    .ov-pos { width: 44px; height: 30px; }
  }
</style>
