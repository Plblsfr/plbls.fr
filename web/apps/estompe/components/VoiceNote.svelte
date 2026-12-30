<script lang="ts">
  import { Icon, BoutonIcone, confirmer, surcoucheOuverte } from '@plbls/ui-svelte'
  import VoiceMessage from './VoiceMessage.svelte'
  import { onDestroy, onMount } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { api } from '../lib/api'
  import { prisesGardees, Recorder } from '../lib/recorder.svelte'
  import { micCause } from '../blocks/vocal/voice.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import { transcriptionOn } from '../blocks/transcription/transcript'
  import type { Attachment } from '../lib/types'

  // `hold` : position du doigt à l'appui (téléphone : enregistrer tant qu'on maintient) ; null : clic (PC).
  let { convKey, hold, replyId, onclose }: { convKey: string; hold: { x: number; y: number } | null; replyId?: string; onclose: () => void } = $props()

  const CANCEL_PX = 80
  const LOCK_PX = 60
  const MIN_MS = 1000
  const A_GARDER_MS = 3000
  const rec = new Recorder()
  // svelte-ignore state_referenced_locally
  let holding = $state(hold !== null)
  let gesture = $state<'' | 'cancel' | 'lock'>('')
  let sending = $state(false)
  let failed = $state(false)
  let preview = $state('')
  // svelte-ignore state_referenced_locally
  const gardee = prisesGardees.get(convKey)
  let starting = $state(!gardee)
  let fini = false
  let quitte = false
  // Transcription (EST-158) : le fichier est envoyé dès qu'on la demande, puis réutilisé à l'envoi du message.
  let up: Promise<Attachment> | null = null
  let known = $state<string | null>(null)
  let text = $state('')
  let transcribing = $state(false)
  let tried = false
  // svelte-ignore state_referenced_locally
  const origin = hold

  const bars = $derived(rec.levels.slice(-40))
  const clock = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`

  onMount(async () => {
    if (gardee) {
      prisesGardees.delete(convKey)
      return rec.reprendre(gardee)
    }
    try {
      await rec.start({ max: app.maximums.voice_minutes * 60_000 || Infinity })
    } catch (e) {
      notify.fail(micCause(e))
      fini = true
      onclose()
      return
    }
    if (quitte) return rec.cancel()
    starting = false
  })

  // Le fichier écouté est une URL locale, libérée dès que l'écoute change.
  $effect(() => {
    const t = rec.take
    if (!t) return
    const url = URL.createObjectURL(t.blob)
    preview = url
    return () => URL.revokeObjectURL(url)
  })

  const dureePrise = () => rec.take?.duration ?? rec.elapsed

  onDestroy(() => {
    quitte = true
    if (fini || dureePrise() < A_GARDER_MS) return rec.cancel()
    const cle = convKey
    void rec.stop().then(() => {
      if (!rec.take) return
      prisesGardees.set(cle, rec.take)
      notify.info('Message vocal gardé : il t’attend dans cette conversation.')
    })
  })

  function move(e: PointerEvent) {
    if (!holding || origin === null) return
    const dx = e.clientX - origin.x
    const dy = e.clientY - origin.y
    gesture = dx < -CANCEL_PX ? 'cancel' : dy < -LOCK_PX ? 'lock' : ''
  }

  function release() {
    if (!holding) return
    holding = false
    if (gesture === 'cancel') return discard()
    if (gesture === 'lock' || starting) {
      gesture = ''
      return
    }
    if (rec.elapsed < MIN_MS) return discard('Message vocal trop court')
    void finish(true)
  }

  // Le système a repris le geste (appel, notification) : on garde l'enregistrement, en mode verrouillé.
  function interrupted() {
    gesture = 'lock'
    release()
  }

  function discard(msg?: string) {
    fini = true
    rec.cancel()
    if (msg) notify.info(msg)
    onclose()
  }

  async function abandonner() {
    if (sending) return
    if (dureePrise() >= A_GARDER_MS && !(await confirmer({ titre: 'Abandonner ce message vocal ?', message: 'Il ne sera pas envoyé, et tu ne pourras pas le retrouver.', action: 'Abandonner', annuler: 'Continuer', destructif: true }))) return
    discard()
  }

  function echap(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || surcoucheOuverte()) return
    e.preventDefault()
    void abandonner()
  }

  /** Arrête l'enregistrement ; `send` enchaîne l'envoi, sinon on passe à l'écoute. */
  async function finish(send: boolean) {
    await rec.stop()
    if (send) await submit()
  }

  // La promesse est mémorisée : la transcription et l'envoi simultanés partagent un seul fichier.
  function ensureUpload(): Promise<Attachment> {
    const t = rec.take!
    return (up ??= api.upload(t.blob, t.name, { duration: t.duration, waveform: t.waveform }).catch((e) => {
      up = null
      throw e
    }))
  }

  async function transcribe(silent = false) {
    if (transcribing || sending || !rec.take) return
    transcribing = true
    try {
      known = text = (await api.transcribe((await ensureUpload()).id)).transcript
    } catch (e) {
      if (!silent) notify.error(e, 'La transcription a échoué')
    } finally {
      transcribing = false
    }
  }

  // Avant l'envoi, la transcription automatique s'affiche dans l'aperçu pour être relue ou retirée.
  $effect(() => {
    if (rec.state === 'review' && transcriptionOn() && prefs.transcribeAuto && !tried) {
      tried = true
      void transcribe(true)
    }
  })

  async function submit() {
    const t = rec.take
    if (!t || sending) return
    sending = true
    failed = false
    try {
      const a = await ensureUpload()
      if (known !== null && text.trim() !== known) await api.setTranscript(a.id, text)
      await app.send(convKey, '', [a.id], replyId)
      // Envoi rapide (sans aperçu) : la transcription arrive ensuite par message.updated.
      if (known === null && !tried && transcriptionOn() && prefs.transcribeAuto) void api.transcribe(a.id).catch(() => {})
      app.reply = null
      fini = true
      onclose()
    } catch (e) {
      // L'enregistrement reste en écoute : « Réessayer » renvoie le même fichier.
      failed = true
      notify.error(e, "Le message vocal n'a pas pu être envoyé")
    } finally {
      sending = false
    }
  }
</script>

<svelte:window onkeydown={echap} onpointermove={move} onpointerup={release} onpointercancel={interrupted} />

<div class="composer-in voice-note" class:cancel={gesture === 'cancel'} class:lock={gesture === 'lock'} class:tenu={holding} class:review={rec.state === 'review'} role="group" aria-label="Message vocal">
  {#if starting}
    <span class="vn-note grow">Ouverture du micro…</span>
  {:else if rec.state === 'recording' && holding}
    <span class="rec"><i></i>{clock(rec.elapsed)}</span>
    <span class="wave grow" aria-hidden="true">{#each bars as v, i (i)}<span style="height: {Math.max(8, v)}%"></span>{/each}</span>
    <span class="hint">
      {gesture === 'cancel' ? 'Relâcher pour annuler' : gesture === 'lock' ? 'Relâcher pour verrouiller' : '← annuler · ↑ verrouiller'}
    </span>
    <span class="vn-hold" aria-hidden="true"><Icon name="mic" size={22} /></span>
  {:else if rec.state === 'recording'}
    <button class="v-ib vn-dgr" onclick={abandonner} aria-label="Annuler l'enregistrement" title="Annuler"><Icon name="corbeille" /></button>
    <span class="rec"><i></i>{clock(rec.elapsed)}</span>
    <span class="wave grow" aria-hidden="true">{#each bars as v, i (i)}<span style="height: {Math.max(8, v)}%"></span>{/each}</span>
    <BoutonIcone icone="pause" label="Mettre en pause et écouter" titre="Pause" onclick={() => finish(false)} />
    <button class="composer-send" onclick={() => finish(true)} aria-label="Envoyer le message vocal" title="Envoyer"><Icon name="envoi" size={18} /></button>
  {:else if rec.state === 'review'}
    <div class="vn-row">
      <button class="v-ib vn-dgr" onclick={abandonner} aria-label="Supprimer le message vocal" title="Supprimer" disabled={sending}><Icon name="corbeille" /></button>
      {#if rec.take}<VoiceMessage apercu={preview} attachment={{ id: '', name: rec.take.name, mime: rec.take.blob.type, size: rec.take.blob.size, expired: false, kind: 'voice', duration_ms: rec.take.duration, waveform: rec.take.waveform }} />{/if}
      <button class="composer-send" class:is-busy={sending} onclick={submit} disabled={sending} aria-label={failed ? 'Réessayer' : 'Envoyer le message vocal'} title={failed ? 'Réessayer' : 'Envoyer'}><Icon name="envoi" size={18} /></button>
    </div>
    {#if failed}<span class="vn-err" role="alert">Le message n’est pas parti. Il est gardé ici : réessaie.</span>{/if}
    {#if !transcriptionOn()}{:else if transcribing}<span class="vn-note"><Icon name="onde" size={14} /> Transcription…</span>
    {:else if known !== null}
      <label class="vn-tr">
        <span class="vn-tr-lbl"><Icon name="onde" size={14} /> Transcription (vide : aucune)</span>
        <textarea class="plbls-input transcript" rows="2" bind:value={text} placeholder="Transcription (vide : aucune)" aria-label="Transcription du message vocal" disabled={sending}></textarea>
      </label>
    {:else}<button class="v-chip line vn-transcribe" onclick={() => transcribe()} disabled={sending}><Icon name="onde" size={14} />Transcrire</button>{/if}
  {/if}
</div>

<style>
  .voice-note { align-items: center; flex-wrap: nowrap; }
  .voice-note.review { flex-direction: column; align-items: stretch; gap: 10px; }
  .voice-note.cancel { box-shadow: inset 0 0 0 2px var(--danger); border-radius: var(--r-l); }
  .voice-note.lock { box-shadow: inset 0 0 0 2px var(--encre); border-radius: var(--r-l); }
  .vn-row { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .rec { display: inline-flex; align-items: center; gap: 8px; padding: 0 4px; font-family: var(--f-mono); font-size: 13px; font-variant-numeric: tabular-nums; color: var(--encre); }
  .rec i { width: 10px; height: 10px; border-radius: 50%; background: var(--danger); animation: pulse 1.2s ease-in-out infinite; }
  .wave { display: flex; align-items: center; gap: 2px; height: 32px; min-width: 60px; color: var(--rose-fonce); }
  .wave span { flex: 1; max-width: 3px; min-height: 3px; border-radius: 2px; background: currentColor; }
  .hint { color: var(--gris); font-size: 13px; white-space: nowrap; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .vn-hold { display: grid; place-items: center; width: 52px; height: 52px; border-radius: 50%; background: var(--rose); color: var(--encre); flex: none; }
  .vn-note { display: inline-flex; align-items: center; gap: 6px; color: var(--gris); font-size: 14px; }
  .vn-err { color: var(--danger); font-size: 14px; }
  .vn-dgr { color: var(--danger); }
  .vn-tr { display: grid; gap: 6px; }
  .vn-tr-lbl { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: var(--gris); }
  .transcript { resize: vertical; }
  .vn-transcribe { align-self: flex-start; cursor: pointer; }
  @media (max-width: 400px) { .tenu .wave { display: none; } .tenu .hint { flex: 1; text-align: right; } }
  @keyframes pulse { 50% { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .rec i { animation: none; } }
  :global(:root[data-motion='reduit']) .rec i { animation: none; }
</style>
