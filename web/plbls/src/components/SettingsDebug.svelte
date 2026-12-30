<script lang="ts">
  import { Icon, Interrupteur, Bouton } from '@plbls/ui-svelte'
  import { tick } from 'svelte'
  import { debug, filterEntries, formatEntry, type Level } from '../../../socle/lib/debuglog.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { telecharger } from '../../../socle/lib/telechargements.svelte'
  import { platform } from '../../../socle/lib/platform'
  import { prefs, type VideoCodecPref } from '../../../socle/lib/prefs.svelte'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'

  const Extra = platform.slots.settingsDebug

  let level = $state<Level | 'all'>('all')
  let query = $state('')
  let box = $state<HTMLElement>()
  const shown = $derived(filterEntries(debug.entries, level, query))
  const all = () => debug.entries.map(formatEntry).join('\n')

  // Suit les nouvelles lignes, sauf si on a remonté le journal pour lire.
  $effect(() => {
    void shown.length
    const el = box
    if (el && el.scrollHeight - el.scrollTop - el.clientHeight < 40) void tick().then(() => (el.scrollTop = el.scrollHeight))
  })

  $effect(() => {
    if (!debug.enabled || !platform.debugStore) return
    void debug.refresh()
    const suivi = setInterval(() => void debug.refresh(), 3000)
    return () => clearInterval(suivi)
  })

  async function copy() {
    try { await navigator.clipboard.writeText(all()); notify.info('Journal copié.') } catch { notify.info('Copie impossible.') }
  }
  function exportLog() {
    void telecharger({ blob: new Blob([all()], { type: 'text/plain' }), nom: `plbls-journal-${new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')}.log` })
  }
</script>

<section class="p-section">
  <div class="p-carte">
    <div class="p-ligne">
      <label class="p-grow" for="codec">Codec vidéo</label>
      <select id="codec" class="plbls-select" bind:value={prefs.videoCodec} onchange={() => { prefs.save(); void voice.restartCamera() }}>
        <option value={'auto' satisfies VideoCodecPref}>Automatique</option>
        <option value={'vp9' satisfies VideoCodecPref}>VP9 (plus net à débit égal, plus de processeur)</option>
        <option value={'h264' satisfies VideoCodecPref}>H.264 (accélération matérielle)</option>
      </select>
    </div>
  </div>
</section>
<section class="p-section">
  <div class="p-carte p-carte-pleine">
    <Interrupteur checked={debug.enabled} onchange={(coche) => debug.setEnabled(coche)} aria-describedby="debug-aide"><strong>Journal technique</strong></Interrupteur>
    <p class="v-note" id="debug-aide">Note ce que fait l’app (vocal, partage d’écran, réseau) pour aider à comprendre un problème. Aucun message ni mot de passe. Il part avec ton prochain signalement.</p>

    {#if Extra && debug.enabled}<div class="debug-extra"><Extra /></div>{/if}

    <div class="debug-bar">
      <select class="plbls-select" aria-label="Niveau" bind:value={level}>
        <option value="all">Tous les niveaux</option>
        <option value="info">Info</option>
        <option value="warn">Avertissement</option>
        <option value="error">Erreur</option>
      </select>
      <input class="plbls-input debug-cherche" type="search" placeholder="Rechercher" aria-label="Rechercher dans le journal" bind:value={query} />
    </div>
    <div class="debug-log v-mono" bind:this={box} role="log" aria-live="off">
      {#each shown as e (e)}
        <div class="debug-{e.l}">{formatEntry(e)}</div>
      {:else}
        <span class="debug-vide">{debug.enabled ? 'Aucune ligne.' : 'Journal arrêté : rien n’est noté.'}</span>
      {/each}
    </div>
    <div class="debug-bar">
      <Bouton variante="contour" compact disabled={!debug.entries.length} onclick={copy}><Icon name="copie" size={16} />Copier</Bouton>
      <Bouton variante="contour" compact disabled={!debug.entries.length} onclick={exportLog}><Icon name="telecharge" size={16} />Exporter</Bouton>
      <span class="debug-pousse"></span>
      <button class="plbls-button plbls-button--compact plbls-button--discret debug-vider" disabled={!debug.entries.length} onclick={() => debug.clear()}>Vider</button>
    </div>
  </div>
</section>

<style>
  .debug-extra { display: flex; flex-direction: column; }
  .debug-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .debug-bar .plbls-select { flex: 0 1 200px; }
  .debug-cherche { flex: 1 1 200px; min-width: 0; }
  .debug-pousse { flex: 1; }
  .debug-vider { color: var(--danger); }
  .debug-log { height: 16rem; overflow: auto; padding: 12px; border-radius: var(--r); background: var(--papier-2); color: var(--encre); font-size: var(--t-min); line-height: 1.6; letter-spacing: 0; white-space: pre-wrap; word-break: break-word; }
  .debug-warn { color: var(--attention); font-weight: 600; }
  .debug-error { color: var(--danger); font-weight: 700; }
  .debug-vide { opacity: 0.75; }
</style>
