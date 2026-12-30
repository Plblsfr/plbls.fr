<script lang="ts">
  import { fermableParRetour } from '../../../socle/lib/retour'
  import { Loader, Icon, confirmer, surcoucheOuverte, BoutonIcone, octets } from '@plbls/ui-svelte'
  import PollModal from './PollModal.svelte'
  import VoiceNote from './VoiceNote.svelte'
  import BoutonDictee from './BoutonDictee.svelte'
  import { Dictee } from '../lib/dictee.svelte'
  import { ZoneDictee } from '../lib/dictee-zone'
  import { tick, onMount, onDestroy, untrack } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { estVideo, sizeLabel, tropLong } from '../lib/files'
  import { api } from '../lib/api'
  import { ajusterHauteur } from '../lib/champ'
  import { aLaSouris, auDoigt } from '../lib/pointeur'
  import { marge } from '../lib/marge.svelte'
  import { positionCaractere } from '../lib/curseur'
  import { ajouterMention, GROUPES, groupesCites, insertMention, mentionAt, SEUIL_CONFIRMATION, suggest } from '../lib/mention'
  import { apercuCitation } from '../lib/markdown'
  import { codeAt, completeCode, emojiByCode, loadEmojiRows, searchEmojis, type EmojiRow } from '../blocks/emojis/emoji'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import GifPicker from '../blocks/gifs/GifPicker.svelte'
  import EmojiPicker from '../blocks/emojis/EmojiPicker.svelte'
  import type { GifResult } from '../lib/types'
  import { avancees, refusFichier, uploadAttachment } from '../blocks/videos/video'
  import { notify } from '../../../socle/lib/ui'
  import { prisesGardees } from '../lib/recorder.svelte'
  import Avatar from './Avatar.svelte'
  import { clearDraft, keepSession, markDraft, persistFiles, restoreFiles, sessionFiles, type DraftFile } from '../lib/drafts.svelte'

  let { convKey }: { convKey: string } = $props()
  const placeholder = 'Écris un message'
  const DOUBLE_TOUCHER = 800
  let envoyeA = 0

  type Pending = DraftFile

  // La vue est recréée à chaque changement de conversation ({#key} dans ChatView).
  // svelte-ignore state_referenced_locally
  const DRAFT = `estompe.draft.${convKey}`
  const loadDraft = () => { try { return localStorage.getItem(DRAFT) ?? '' } catch { return '' } }
  const saveDraft = (v: string) => { try { v ? localStorage.setItem(DRAFT, v) : localStorage.removeItem(DRAFT) } catch { /* stockage indisponible */ } }

  // svelte-ignore state_referenced_locally
  let text = $state(loadDraft())
  let gif = $state(false)
  let lastTyping = 0
  const reply = $derived(app.reply?.key === convKey ? app.reply.message : null)
  // Le champ est retiré pendant l'enregistrement vocal : sa référence est mise à jour par bind:this.
  // svelte-ignore non_reactive_update
  let ta: HTMLTextAreaElement
  let reponseVue = app.reply
  $effect(() => {
    const r = app.reply
    if (r && r !== reponseVue && r.key === convKey) ta?.focus()
    reponseVue = r
  })
  // svelte-ignore state_referenced_locally
  let files = $state<Pending[]>(sessionFiles(convKey) ?? [])
  // svelte-ignore state_referenced_locally
  keepSession(convKey, files)
  let warned = false
  let ready = $state(false) // pas d'enregistrement avant la lecture du brouillon de fichiers
  let dragging = $state(false)
  let emoji = $state(false)
  let emojiAuDoigt = $state(false)
  let caret = $state(0)
  let sel = $state(0)
  // svelte-ignore state_referenced_locally
  let seq = Math.max(0, ...files.map((f) => f.key))
  let pollOpen = $state(false)
  // svelte-ignore state_referenced_locally
  let voiceOn = $state(prisesGardees.has(convKey))
  let voiceHold = $state<{ x: number; y: number } | null>(null)
  let plus = $state(false)
  $effect(() => { if (plus) return fermableParRetour(() => (plus = false)) })
  let fileInput = $state<HTMLInputElement>()

  const dictee = new Dictee()
  onDestroy(() => dictee.abandonner())
  function dicter() {
    const zone = new ZoneDictee(text, ta.selectionStart, ta.selectionEnd)
    return (dicte: string) => {
      const r = ta && zone.ecrire(text, dicte)
      if (!r) return false
      const suivre = ta.selectionStart === ta.selectionEnd
      text = r.texte
      typed()
      void tick().then(() => { if (!ta) return; if (suivre) ta.setSelectionRange(r.curseur, r.curseur); sync(); ta.scrollTop = ta.scrollHeight })
      return true
    }
  }

  let ecarte = $state<number | null>(null)
  const mentionLue = $derived(mentionAt(text, caret))
  const mention = $derived(mentionLue?.start === ecarte ? null : mentionLue)
  const options = $derived(mention ? suggest(mention.query, [...app.pseudosOf(convKey), ...app.groupSuggestionsOf(convKey)], app.pseudo, (p) => app.nomDuPseudo(convKey, p)) : [])
  const serveurId = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server.id : undefined)
  function personne(pseudo: string): { id: string; pseudo: string } | undefined {
    if (serveurId) return app.details[serveurId]?.members.find((m) => m.pseudo === pseudo)
    const other = app.dms.find((d) => `d:${d.id}` === convKey)?.other
    return other?.pseudo === pseudo ? other : undefined
  }
  const canAttach = $derived(app.canConv(convKey, 'attach_files'))
  const gifs = $derived(app.on('gifs') && app.peut('gifs.use'))
  const canPoll = $derived(app.canConv(convKey, 'create_polls'))
  let rows = $state<EmojiRow[]>([])
  let rowsLoading = $state(false)
  const codeLu = $derived(codeAt(text, caret))
  const code = $derived(codeLu?.start === ecarte ? null : codeLu)
  $effect(() => { if (!mentionLue && !codeLu) ecarte = null })
  const codeOptions = $derived(code && rows.length ? searchEmojis(rows, code.query, 8) : [])
  const long = $derived(tropLong(text, app.maximums.message_length))
  const canSend = $derived(!long && !files.some((f) => f.failed) && (text.trim().length > 0 || files.length > 0))

  $effect(() => { void options; void codeOptions; sel = 0 })

  let boite = $state<HTMLDivElement>()
  let suggestX = $state<number | null>(null)
  const debutSuggest = $derived(options.length ? mention?.start : code ? code.start : undefined)
  $effect(() => {
    const debut = debutSuggest
    if (debut === undefined || !ta || !boite) { suggestX = null; return }
    suggestX = ta.getBoundingClientRect().left - boite.getBoundingClientRect().left + positionCaractere(ta, debut)
  })

  // Un emoji personnalisé du même nom garde la priorité sur l'emoji standard.
  const known = (name: string) => (emojis.resolve(name) ? undefined : emojiByCode(name))

  function needRows(): Promise<EmojiRow[]> {
    rowsLoading = true
    return loadEmojiRows().then((r) => (rows = r)).finally(() => (rowsLoading = false))
  }
  $effect(() => { if (code && !untrack(() => rows.length || rowsLoading)) void needRows().catch(() => {}) })

  /** Convertit « :nom: » dès que le second « : » est tapé. */
  function convert() {
    const r = completeCode(ta.value, ta.selectionStart, known)
    if (!r && !rows.length && completeCode(ta.value, ta.selectionStart, () => ':')) void needRows().then(convert, () => {})
    if (!r) return
    text = r.text
    void tick().then(() => { ta.setSelectionRange(r.caret, r.caret); sync() })
  }

  const resize = () => ajusterHauteur(ta, 220)

  function sync() {
    caret = ta.selectionStart
    resize()
  }

  $effect(() => {
    const d = app.mentionDemandee
    if (!d || d.key !== convKey) return
    untrack(() => {
      app.mentionDemandee = null
      text = ajouterMention(text, d.pseudo)
      void tick().then(() => { if (!ta) return; ta.focus(); ta.setSelectionRange(text.length, text.length); sync() })
    })
  })

  $effect(() => {
    const d = app.fichiersAJoindre
    if (!ready || !d || d.key !== convKey) return
    untrack(() => {
      app.fichiersAJoindre = null
      void addFiles(d.fichiers)
    })
  })

  // Brouillon conservé par conversation, et signal « écrit… » au plus toutes les 3 s.
  $effect(() => {
    const v = text
    const t = setTimeout(() => saveDraft(v), 300)
    return () => clearTimeout(t)
  })
  function typed() {
    if (!text.trim() || Date.now() - lastTyping < 3000) return
    lastTyping = Date.now()
    api.typing(convKey).catch(() => {})
  }
  onMount(() => {
    if (ta) resize()
    const actif = document.activeElement
    if (!surcoucheOuverte() && !actif?.matches('input, textarea, [role="tab"]:focus-visible')) prendreFocus()
    // Redémarrage : les fichiers du brouillon sont renvoyés (jamais deux fois : la session les garde en mémoire).
    if (files.length) ready = true
    else void restoreFiles(convKey).then((fs) => { if (!files.length && fs.length) void addFiles(fs); ready = true })
  })
  const ENVOIS_SIMULTANES = 3
  const release = (f: Pending) => f.preview && URL.revokeObjectURL(f.preview)
  const drop = (f: Pending) => { release(f); files = files.filter((x) => x.key !== f.key); keepSession(convKey, files) }
  // Les aperçus restent valides tant que le brouillon existe : ils ne sont libérés qu'à l'envoi ou à la suppression.
  onDestroy(() => saveDraft(text)) // changement de conversation avant la fin du délai d'enregistrement

  $effect(() => {
    const kept = files.filter((f) => f.file && !f.failed).map((f) => f.file!)
    markDraft(convKey, files.length > 0 || text.length > 0 || voiceOn)
    if (ready) void persistFiles(convKey, kept).then((ok) => {
      if (!ok && !warned) { warned = true; notify.info('Fichiers trop lourds pour être gardés : ils se perdent si tu fermes l’app') }
    })
  })

  const prendreFocus = () => { if (aLaSouris()) ta?.focus() }

  function pickFiles() {
    plus = false
    fileInput?.click()
  }

  function openPoll() {
    plus = false
    pollOpen = true
  }

  function closeGif() {
    gif = false
    ta?.focus()
  }

  async function sendGif(g: GifResult) {
    closeGif()
    try {
      const a = await api.gifImport(g.url)
      void app.envoyer(convKey, '', [{ key: 0, id: a.id, name: a.name, size: a.size }], reply ?? undefined)
      app.reply = null
    } catch (e) {
      notify.error(e, "Le GIF n'a pas pu être envoyé")
    }
  }

  async function addFiles(list: Iterable<File>) {
    if (!canAttach) return
    const attente = [...list].map((file) => {
      const media = /^(image\/(png|jpe?g|gif|webp)|video\/(mp4|webm|quicktime))$/.test(file.type)
      files.push({ key: ++seq, file, name: file.name, size: file.size, preview: media ? URL.createObjectURL(file) : undefined, video: file.type.startsWith('video/') || estVideo(file) })
      return files[files.length - 1]
    })
    await Promise.all(Array.from({ length: ENVOIS_SIMULTANES }, async () => {
      for (let f = attente.shift(); f; f = attente.shift()) if (files.some((x) => x.key === f!.key)) await televerser(f)
    }))
  }

  async function televerser(entry: Pending) {
    entry.failed = false
    entry.refus = undefined
    try {
      const a = await uploadAttachment(entry.file!)
      entry.id = a.id
      entry.name = a.name
      entry.size = a.size
    } catch (e) {
      entry.failed = true
      entry.refus = refusFichier(e)
    }
  }

  function onpaste(e: ClipboardEvent) {
    const fs = [...(e.clipboardData?.files ?? [])]
    if (fs.length) { e.preventDefault(); void addFiles(fs) }
  }

  function ondrop(e: DragEvent) {
    e.preventDefault()
    dragging = false
    if (e.dataTransfer?.files.length) void addFiles(e.dataTransfer.files)
  }

  function pick(pseudo: string) {
    if (!mention) return
    const r = insertMention(text, caret, mention.start, pseudo)
    text = r.text
    void tick().then(() => { ta.focus(); ta.setSelectionRange(r.caret, r.caret); sync() })
  }

  function pickCode(r: EmojiRow) {
    if (!code) return
    const at = code.start + r[0].length
    text = text.slice(0, code.start) + r[0] + text.slice(caret)
    void tick().then(() => { ta.focus(); ta.setSelectionRange(at, at); sync() })
  }

  async function send() {
    await dictee.arreter()
    if (!canSend) return
    if (app.canConv(convKey, 'mention_everyone')) {
      const touches = Math.max(0, ...groupesCites(text).map((g) => app.groupCountOf(convKey, g) ?? 0))
      if (touches > SEUIL_CONFIRMATION && !(await confirmer({ titre: 'Mentionner beaucoup de monde', message: `Ce message notifie ${touches} personnes. L'envoyer ?`, action: 'Envoyer' }))) return
    }
    void app.envoyer(convKey, text.trim(), files.map((f) => ({ ...f })), reply ?? undefined)
    envoyeA = Date.now()
    text = ''
    saveDraft('')
    app.reply = null
    emoji = false
    files = []
    clearDraft(convKey)
    keepSession(convKey, files)
    await tick()
    resize()
    ta.focus()
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && auDoigt()) return
    if (options.length) {
      if (e.key === 'ArrowDown') { e.preventDefault(); sel = (sel + 1) % options.length; return }
      if (e.key === 'ArrowUp') { e.preventDefault(); sel = (sel - 1 + options.length) % options.length; return }
      if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); pick(options[sel]); return }
      if (e.key === 'Escape') { e.preventDefault(); ecarte = mentionLue!.start; return }
    }
    if (codeOptions.length) {
      if (e.key === 'ArrowDown') { e.preventDefault(); sel = (sel + 1) % codeOptions.length; return }
      if (e.key === 'ArrowUp') { e.preventDefault(); sel = (sel - 1 + codeOptions.length) % codeOptions.length; return }
      if (e.key === 'Enter' || e.key === 'Tab') { e.preventDefault(); pickCode(codeOptions[sel]); return }
      if (e.key === 'Escape') { e.preventDefault(); ecarte = codeLu!.start; return }
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); void send() }
  }

  function echap(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || surcoucheOuverte() || marge.superposee) return
    if (plus) plus = false
    else if (reply && !voiceOn) app.reply = null
    else return
    e.preventDefault()
    ta?.focus()
  }

  /** Insère un emoji (ou le code d'un emoji personnalisé) au curseur ; `keep` (Maj+clic) laisse le sélecteur ouvert. */
  function addEmoji(e: string, keep = false) {
    const at = ta.selectionStart
    text = text.slice(0, at) + e + text.slice(ta.selectionEnd)
    if (!keep) emoji = false
    void tick().then(() => { if (!keep) ta.focus(); ta.setSelectionRange(at + e.length, at + e.length); sync() })
  }

  function closeEmoji() {
    emoji = false
    ta?.focus()
  }

  /** Téléphone : appui maintenu pour enregistrer. PC : un clic démarre (voir onclick). */
  function voicePress(e: PointerEvent) {
    if (e.pointerType === 'mouse' || Date.now() - envoyeA < DOUBLE_TOUCHER) return
    voiceHold = { x: e.clientX, y: e.clientY }
    voiceOn = true
  }

  function voiceClick() {
    if (voiceOn || Date.now() - envoyeA < DOUBLE_TOUCHER) return
    voiceHold = null
    voiceOn = true
  }

  async function closeVoice() {
    voiceOn = false
    await tick()
    prendreFocus()
  }
</script>

<svelte:window onkeydown={echap} onpointerdown={(e) => {
  const t = e.target as Element
  if (gif && !t.closest?.('.gif-anchor')) closeGif()
  if (emoji && !t.closest?.('.emoji-anchor')) emoji = false
  if (plus && !t.closest?.('.plus-anchor')) plus = false
}} />
<div
  bind:this={boite}
  class="composer"
  style:--suggest-x={suggestX === null ? null : `${suggestX}px`}
  class:dropping={dragging && canAttach}
  role="group"
  aria-label="Nouveau message"
  ondragover={(e) => { e.preventDefault(); dragging = true }}
  ondragleave={(e) => { if (!(e.currentTarget as Element).contains(e.relatedTarget as Node)) dragging = false }}
  {ondrop}
>
  {#if options.length}
    <div class="v-menu composer-suggest" role="listbox" aria-label="Mentionner">
      <div class="v-mh" aria-hidden="true">Mentionner</div>
      {#each options as o, i}
        <button class="v-mi" role="option" aria-selected={i === sel} class:on={i === sel} onmousedown={(e) => { e.preventDefault(); pick(o) }}>{#if !GROUPES[o]}{@const p = personne(o)}{#if p}<Avatar pseudo={p.pseudo} userId={p.id} serverId={serveurId} size="sm" />{/if}{/if}<span class="composer-suggest-main">@{app.nomDuPseudo(convKey, o)}</span>{#if !GROUPES[o] && personne(o)}<span class="composer-suggest-sub">{app.nomDuPseudo(convKey, o) === o ? '' : `${o} · `}{app.presenceOf(personne(o)!.id) === 'off' ? 'hors ligne' : 'en ligne'}</span>{/if}{#if GROUPES[o]}<span class="composer-suggest-sub">{GROUPES[o]}{#if app.groupCountOf(convKey, o) !== null} · {app.groupCountOf(convKey, o)}{/if}</span>{/if}</button>
      {/each}
    </div>
  {/if}
  {#if codeOptions.length}
    <div class="v-menu composer-suggest" role="listbox" aria-label="Emojis">
      <div class="v-mh" aria-hidden="true">Emojis · :{code?.query}</div>
      {#each codeOptions as r, i}
        <button class="v-mi" role="option" aria-selected={i === sel} class:on={i === sel} onmousedown={(e) => { e.preventDefault(); pickCode(r) }}><span class="composer-suggest-emoji">{r[0]}</span><span class="composer-suggest-main">:{r[1]}:</span></button>
      {/each}
    </div>
  {:else if code && rowsLoading}
    <div class="v-menu composer-suggest" role="status">
      <div class="v-mh">Emojis · :{code.query}</div>
      <div class="v-mi composer-suggest-attente">Chargement…</div>
    </div>
  {/if}
  {#if pollOpen}<PollModal {convKey} onclose={() => (pollOpen = false)} />{/if}
  {#if canAttach}<input bind:this={fileInput} type="file" multiple hidden onchange={(e) => { void addFiles([...(e.currentTarget.files ?? [])]); e.currentTarget.value = ''; prendreFocus() }} />{/if}

  <div class="composer-ligne">
    {#if !voiceOn}
      {#if canAttach || canPoll || gifs}
        <span class="plus-anchor">
          <BoutonIcone icone="plus" label="Joindre ou créer" titre="Joindre un fichier ou créer un sondage" class="composer-ib" onclick={() => { plus = !plus; gif = false; emoji = false }} aria-haspopup="true" aria-expanded={plus} />
          {#if plus}
            <div class="v-menu composer-plus">
              {#if canAttach}<button class="v-mi" onclick={pickFiles} title="Joindre un fichier ({sizeLabel(app.limits.file)} max)"><Icon name="trombone" size={16} />Joindre un fichier<span class="composer-plus-note">{sizeLabel(app.limits.file)} max</span></button>{/if}
              {#if canPoll}<button class="v-mi" onclick={openPoll} aria-haspopup="dialog" title="Créer un sondage"><Icon name="sondage" size={16} />Sondage</button>{/if}
              {#if gifs}<button class="v-mi composer-plus-gif" onclick={() => { plus = false; gif = true }} aria-haspopup="dialog"><Icon name="gif" size={16} />GIF</button>{/if}
            </div>
          {/if}
        </span>
      {/if}
    {/if}
    <div class="composer-box">
      {#if dragging && canAttach}
        <div class="composer-drop" aria-hidden="true"><Icon name="envoie" size={22} /><span>Dépose pour joindre · {sizeLabel(app.limits.file)} max par fichier</span></div>
      {/if}
      {#if reply}
        <div class="reply-bar">
          <Icon name="repondre" size={15} /><span class="reply-bar-text">Réponse à <span class="reply-bar-who">{app.nomDe(reply.author.id, reply.author.pseudo, serveurId)}</span> : {apercuCitation(reply.content).slice(0, 80)}</span>
          <BoutonIcone icone="x" label="Annuler la réponse" taille="sm" onclick={() => (app.reply = null)} />
        </div>
      {/if}

      {#if files.length}
        <div class="pending">
          {#each files as f (f.key)}
            {#if f.preview}
              <span class="thumb" class:failed={f.failed} title="{f.name} · {octets(f.size)}">
                {#if f.video}<video src={f.preview + '#t=0.1'} muted preload="metadata"></video>{:else}<img src={f.preview} alt={f.name} />{/if}
                {#if f.video}<span class="thumb-badge"><Icon name="film" size={12} /></span>{/if}
                {#if !f.id && !f.failed}<span class="thumb-wait"><Loader size="sm" label="Envoi de {f.name}" /></span>{#if f.file && avancees.has(f.file)}<span class="thumb-pct">{avancees.get(f.file)} %</span>{/if}{:else if f.failed && f.refus?.definitif}<span class="thumb-wait thumb-refus"><Icon name="alerte" size={20} /></span>{:else if f.failed}<button class="thumb-wait thumb-failed" onclick={() => void televerser(f)} aria-label="Réessayer l'envoi de {f.name}" title="Envoi impossible : réessayer">Réessayer</button>{/if}
                <button class="thumb-x" onclick={() => drop(f)} aria-label="Retirer {f.name}"><Icon name="x" size={13} /></button>
              </span>
            {:else}
              <span class="file-chip" class:expired={f.failed}>
                <Icon name="trombone" size={15} /> <span class="v-ell">{f.name}</span> {#if f.failed && !f.refus?.definitif}<button class="file-chip-retry" onclick={() => void televerser(f)} aria-label="Réessayer l'envoi de {f.name}" title="Envoi impossible : réessayer">Réessayer</button>{:else}<span class="file-chip-size">{f.id || f.failed ? octets(f.size) : f.file && avancees.has(f.file) ? `${avancees.get(f.file)} %` : 'envoi…'}</span>{/if}
                <button class="file-chip-x" onclick={() => drop(f)} aria-label="Retirer {f.name}"><Icon name="x" size={13} /></button>
              </span>
            {/if}
          {/each}
        </div>
        {#each files.filter((f) => f.refus) as f (f.key)}<p class="composer-refus" role="alert">{f.name} : {f.refus!.texte}</p>{/each}
      {/if}
      {#if long}<p class="composer-refus" role="alert">Message trop long : {app.maximums.message_length.toLocaleString('fr-FR')} signes au plus.</p>{/if}

      {#if voiceOn}
        <VoiceNote {convKey} hold={voiceHold} replyId={reply?.id} onclose={closeVoice} />
      {:else}
      <div class="composer-in">
        <textarea
          bind:this={ta}
          bind:value={text}
          rows="1"
          enterkeyhint={auDoigt() ? 'enter' : 'send'}
          placeholder={dictee.phase === 'ecoute' ? 'Je t’écoute…' : placeholder}
          aria-label={placeholder}
          oninput={() => { sync(); typed(); convert() }}
          onclick={sync}
          onkeyup={(e) => { if (!['Enter', 'ArrowUp', 'ArrowDown', 'Tab'].includes(e.key)) sync() }}
          {onkeydown}
          {onpaste}
        ></textarea>
        {#if app.maximums.message_length && text.length > app.maximums.message_length - 500}<span class="composer-count" class:over={long}>{[...text.trim()].length} / {app.maximums.message_length}</span>{/if}
        <span class="gif-anchor">
          {#if gifs}<BoutonIcone icone="gif" label="GIF" class="composer-ib" onclick={() => { gif ? closeGif() : (gif = true); emoji = false; plus = false }} aria-expanded={gif} />{/if}
          {#if gif}<GifPicker onpick={sendGif} onclose={closeGif} />{/if}
        </span>
        <span class="emoji-anchor">
          <BoutonIcone icone="sourire" label="Emojis" class="composer-ib" onclick={(e) => { emojiAuDoigt = 'pointerType' in e && e.pointerType === 'touch'; emoji ? closeEmoji() : (emoji = true); gif = false; plus = false }} aria-expanded={emoji} aria-haspopup="dialog" />
          {#if emoji}<EmojiPicker onpick={addEmoji} onclose={closeEmoji} recherche={!emojiAuDoigt} />{/if}
        </span>
        <BoutonDictee {dictee} commencer={dicter} class="composer-ib" />
      </div>
      {/if}
    </div>
    {#if !voiceOn}
      {#if text.trim() || files.length || dictee.actif}
        <button class="composer-send" disabled={!canSend} onclick={send} aria-label="Envoyer" title="Envoyer"><Icon name="envoi" size={18} /></button>
      {:else if canAttach}
        <button class="composer-send" onpointerdown={voicePress} onclick={voiceClick} aria-label="Message vocal" title="Message vocal"><Icon name="mic" size={18} /></button>
      {/if}
    {/if}
  </div>
</div>
