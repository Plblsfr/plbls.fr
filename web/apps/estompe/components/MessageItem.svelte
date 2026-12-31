<script lang="ts">
  import { Icon, ctx, menuFrom, selectionIn, selectAll, type MenuItem, confirmer, Bouton, BoutonIcone, BoutonFichier } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { api } from '../lib/api'
  import { actionsPersonne, blocages } from '../lib/blocages.svelte'
  import { apercuCitation, renderMarkdown, firstLink } from '../lib/markdown'
  import RoleBadge from './RoleBadge.svelte'
  import BadgeInline from '../blocks/badges/BadgeInline.svelte'
  import { timeOf, isBot } from '../../../socle/lib/format'
  import { couleurLisible, nameColor } from '../lib/roles'
  import { QUICK_REACTIONS, reactionTitle } from '../blocks/emojis/emoji'
  import EmojiPicker from '../blocks/emojis/EmojiPicker.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import { emojis } from '../blocks/emojis/emojis.svelte'
  import { spoilers } from '../lib/spoilers'
  import type { Message, Read } from '../lib/types'
  import Avatar from './Avatar.svelte'
  import { openProfile } from '../lib/profile.svelte'
  import PollCard from './PollCard.svelte'
  import AttachmentView from './AttachmentView.svelte'
  import EditAttachments, { type EditItem } from './EditAttachments.svelte'
  import VoiceMessage from './VoiceMessage.svelte'
  import LinkCard from '../blocks/apercu-liens/LinkCard.svelte'
  import { carteInscrite, lienPartage, sansLienPartage } from '../../../socle/lib/partage'
  import PartageCard from './PartageCard.svelte'
  import { fermeDehors, placePopup, popupAt } from '../lib/popup'
  import { tick, untrack } from 'svelte'
  import { ajusterHauteur } from '../lib/champ'
  import { cleCorrection, noterBrouillon, relireBrouillon } from '../lib/drafts.svelte'
  import { tropLong } from '../lib/files'
  import { auDoigt } from '../lib/pointeur'
  import { telecharger } from '../../../socle/lib/telechargements.svelte'

  let { message: m, cont, pseudos, convKey, readers = [], fresh = false, aller }: { message: Message; cont: boolean; pseudos: string[]; convKey: string; readers?: Read[]; fresh?: boolean; aller?: (id: string) => Promise<void> } = $props()

  const MAX_READERS = 5
  let seen = $state(false)
  const readTitle = $derived(readers.map((r) => `${nom(r.user_id, r.pseudo)} · ${timeOf(r.read_at)}`).join('\n'))

  const nom = (id: string, pseudo: string) => app.nomDe(id, pseudo, serverId)

  const mine = $derived(m.author.id === app.meId && !m.system)
  const mentioned = $derived(!mine && !m.system && !!app.meId && m.mentions?.includes(app.meId))
  const fullDate = $derived(new Date(m.created_at).toLocaleString('fr-FR'))
  const manage = $derived(app.canConv(convKey, 'manage_messages') && !m.system)
  const canPin = $derived(mine || manage)
  const canRemove = $derived(mine || manage)
  const canReact = $derived(app.canConv(convKey, 'add_reactions'))
  const serverId = $derived(convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server.id : undefined)
  const authorColor = $derived(serverId ? couleurLisible(nameColor(app.details[serverId], app.details[serverId]?.members.find((x) => x.id === m.author.id))) : undefined)
  let montre = $state(false)
  const cache = $derived(!!serverId && !m.system && !montre && blocages.a(m.author.id))
  let body = $state<HTMLElement>()

  // Pose l'image des emojis personnalisés (téléchargée avec l'authentification) sur leurs <span class="cemoji">.
  $effect(() => {
    void html
    body?.querySelectorAll<HTMLElement>('.cemoji').forEach((el) => {
      const e = emojis.resolve(el.textContent?.replaceAll(':', '') ?? '', serverId)
      if (!e) return
      const src = emojis.src(e.id)
      if (!src) return
      el.style.backgroundImage = `url("${src}")`
      el.setAttribute('role', 'img')
      el.setAttribute('aria-label', `:${e.name}:`)
      el.title = `:${e.name}:`
      el.classList.add('ready')
    })
    if (!body) return
    const cemojis = body.querySelectorAll('.cemoji.ready')
    const reste = [...body.querySelectorAll('.cemoji.ready, .edited')].reduce((t, el) => t.replace(el.textContent ?? '', ''), body.textContent ?? '')
    body.classList.toggle('emojis-seuls', cemojis.length > 0 && cemojis.length <= 27 && !reste.replace(/\p{Extended_Pictographic}|\p{Regional_Indicator}|[\u{1F3FB}-\u{1F3FF}]|\u200d|\ufe0f|\s/gu, '').length)
  })

  async function jumpTo(id: string) {
    if (aller) return aller(id)
    const el = document.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)
    if (!el) return notify.info('Ce message est plus haut dans l\'historique.')
    el.scrollIntoView({ block: 'center', behavior: 'smooth' })
    el.classList.add('flash')
    setTimeout(() => el.classList.remove('flash'), 2500)
  }

  async function togglePin() {
    try {
      if (m.pinned_at) {
        const { id } = m
        await api.unpin(id)
        notify.annulable('Message désépinglé.', () => api.pin(id))
      } else await api.pin(m.id)
    } catch (e) {
      notify.error(e, 'Épinglage impossible')
    }
  }
  const link = $derived(prefs.showPreviews ? firstLink(m.content) : null)
  let lienIntegre = $state(false)
  const lie = $derived(lienPartage(m.content))
  const carte = $derived(lie ? carteInscrite(lie.genre) : undefined)
  const partage = $derived(carte && !app.ouvert(carte.service) ? null : lie)
  let partageIntegre = $state(false)
  const texte = $derived(partage && partageIntegre ? sansLienPartage(m.content) : lienIntegre && link ? m.content.replace(link, '').trim() : m.content)
  const html = $derived(renderMarkdown(texte, pseudos, emojis.names(), (p) => app.nomDuPseudo(convKey, p)))

  type Correction = { texte: string; fichiers: Message['attachments'] }
  const correction = untrack(() => (mine ? relireBrouillon<Correction>(cleCorrection(m.id)) : null))
  let editing = $state(!!correction)
  let draft = $state(correction?.texte ?? '')
  let champ = $state<HTMLTextAreaElement>()
  let glisse = $state(false)
  let picker = $state(false)
  let pickerAuDoigt = $state(false)
  let pickerFrom: HTMLElement | null = null

  let items = $state<EditItem[]>(correction?.fichiers.map((att, key) => ({ key, att, name: att.name })) ?? [])
  let attach = $state<EditAttachments>()
  let proposeDelete = $state(false)
  const uploading = $derived(items.some((i) => !i.att && !i.failed))

  function startEdit() {
    draft = m.content
    items = m.attachments.map((att, key) => ({ key, att, name: att.name }))
    proposeDelete = false
    editing = true
    void tick().then(() => {
      champ?.focus()
      champ?.setSelectionRange(draft.length, draft.length)
    })
  }

  $effect(() => {
    void draft
    if (champ) ajusterHauteur(champ, window.innerHeight / 2)
  })

  $effect(() => {
    if (!editing) return
    const fichiers = items.flatMap((i) => (i.att ? [i.att] : []))
    const pareil = draft === m.content && fichiers.length === m.attachments.length && fichiers.every((f, i) => f.id === m.attachments[i].id)
    noterBrouillon(cleCorrection(m.id), pareil ? null : { texte: draft, fichiers })
  })

  function finirCorrection() {
    editing = false
    noterBrouillon(cleCorrection(m.id), null)
  }

  async function saveEdit() {
    const text = draft.trim()
    if (uploading || items.some((i) => i.failed) || tropLong(text, app.maximums.message_length)) return
    if (!text && items.length === 0) return void (proposeDelete = true)
    const ids = items.map((i) => i.att!.id)
    const same = ids.length === m.attachments.length && ids.every((id, i) => id === m.attachments[i].id)
    if (text === m.content && same) return finirCorrection()
    try {
      const updated = await api.editMessage(m.id, text, same ? undefined : ids)
      Object.assign(m, { content: updated.content, edited_at: updated.edited_at, mentions: updated.mentions, attachments: updated.attachments })
      finirCorrection()
    } catch (e) {
      notify.error(e, 'Modification impossible')
    }
  }

  function editPaste(e: ClipboardEvent) {
    const fs = [...(e.clipboardData?.files ?? [])]
    if (fs.length) { e.preventDefault(); void attach?.add(fs) }
  }

  function editKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !auDoigt()) { e.preventDefault(); void saveEdit() }
    if (e.key === 'Escape') { e.preventDefault(); finirCorrection() }
  }

  async function remove() {
    if (!(await confirmer({ titre: 'Supprimer ce message ?', message: 'Cette action est définitive.', action: 'Supprimer', destructif: true }))) return
    await app.deleteMessage(convKey, m.id).catch((e) => notify.error(e, 'Suppression impossible'))
  }

  const copy = (t: string, quoi: string) => void navigator.clipboard.writeText(t).then(() => notify.ok(quoi), (e) => notify.error(e, 'Copie impossible'))
  const vocal = $derived(m.attachments.find((a) => a.kind === 'voice' && !a.expired))
  const menu = (reagir = true): MenuItem[] => m.system ? [] : [
    ...(reagir && canReact ? [
      { label: 'Réagir', rapides: QUICK_REACTIONS.slice(0, 3).map((e) => ({ label: `Réagir avec ${e}`, texte: e, run: () => void react(e) })) },
      { label: 'Plus de réactions', run: ouvrirPicker },
    ] : []),
    { label: 'Répondre', run: () => app.repondre(convKey, m) },
    ...(m.reactions.length ? [{ label: 'Voir les réactions', run: () => (who = m.reactions[0].emoji) }] : []),
    ...(body && selectionIn(body) ? [{ label: 'Copier la sélection', run: () => copy(selectionIn(body!), 'Texte copié.') }] : []),
    ...(body ? [{ label: 'Sélectionner le texte', run: () => selectAll(body!) }] : []),
    ...(m.content ? [{ label: 'Copier le message', run: () => copy(m.content, 'Message copié.') }] : []),
    ...(vocal ? [{ label: 'Télécharger', run: () => void telecharger({ url: () => api.fileDownloadUrl(vocal.id), nom: vocal.name, taille: vocal.size }) }] : []),
    ...(canPin ? [{ label: m.pinned_at ? 'Désépingler' : 'Épingler', run: togglePin }] : []),
    ...(mine ? [{ label: 'Modifier', run: startEdit }] : []),
    ...(canRemove ? [{ label: 'Supprimer', run: () => void remove(), danger: true }] : []),
    ...actionsPersonne(m.author.id, m.author.pseudo, app.meId, { id: m.id, content: m.content, created_at: m.created_at, attachments: m.attachments, lieu: serverId ? `salon « ${app.channel(convKey.slice(2))?.channel.name ?? '?'} »` : 'message privé' }),
  ]

  let who = $state<string | null>(null) // emoji dont on affiche les personnes (appui long ou clic droit)
  const whoReaction = $derived(m.reactions.find((r) => r.emoji === who))

  let racine: HTMLElement
  function ouvrirPicker() {
    pickerFrom = racine
    pickerAuDoigt = auDoigt()
    picker = true
  }

  function togglePicker(e: MouseEvent) {
    pickerFrom = e.currentTarget as HTMLElement
    pickerAuDoigt = 'pointerType' in e && e.pointerType === 'touch'
    picker = !picker
  }

  function nearPicker(node: HTMLElement) {
    const placer = () => {
      const a = (pickerFrom?.isConnected ? pickerFrom : node.parentElement!).getBoundingClientRect()
      const { left, top } = placePopup(a, node.offsetWidth, node.offsetHeight, window.innerWidth, window.innerHeight)
      node.style.left = `${left}px`
      node.style.top = `${top}px`
    }
    placer()
    const ro = new ResizeObserver(placer)
    ro.observe(node)
    return { destroy: () => ro.disconnect() }
  }

  function closePicker() {
    picker = false
    pickerFrom?.focus()
  }

  const customReaction = (e: string) => (/^:[a-z0-9_]{2,32}:$/.test(e) ? emojis.resolve(e.slice(1, -1), serverId) : undefined)
  $effect(() => {
    if (!picker) return
    const away = (e: Event) => {
      const t = e.target as Element
      if (!t.closest?.('.msg-picker') && !t.closest?.('[data-picker]')) picker = false
    }
    window.addEventListener('pointerdown', away, true)
    window.addEventListener('touchmove', away, { capture: true, passive: true })
    window.addEventListener('wheel', away, { capture: true, passive: true })
    return () => {
      window.removeEventListener('pointerdown', away, true)
      window.removeEventListener('touchmove', away, true)
      window.removeEventListener('wheel', away, true)
    }
  })

  function moreActions(e: MouseEvent) {
    const items = menu(false)
    if (items.length) menuFrom(e.currentTarget as Element, items)
  }

  async function react(emoji: string, keep = false) {
    if (!keep) picker = false
    try { await app.toggleReaction(m, emoji) } catch (e) { notify.error(e, 'Réaction impossible') }
  }

  // Barre d'actions au-dessus du message ; dessous s'il n'y a pas la place dans le fil (premier message visible).
  let below = $state(false)
  let actif = $state(false)
  function placeTools(e: MouseEvent) {
    actif = true
    const el = e.currentTarget as HTMLElement
    below = el.getBoundingClientRect().top - (el.closest('.messages')?.getBoundingClientRect().top ?? 0) < 36
  }
</script>

{#if cache}
<article class="msg system" data-id={m.id}>
  <div class="msg-gutter"></div>
  <p class="msg-cache">Message d’une personne bloquée <Bouton variante="lien" compact onclick={() => (montre = true)}>Afficher</Bouton></p>
</article>
{:else}
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<article bind:this={racine} class="msg" class:cont class:head={!cont} class:first={!cont} class:mine class:system={m.system} class:ment={mentioned} class:v-anim-monte={fresh} class:editing data-id={m.id} tabindex="0" use:ctx={menu} onmouseenter={placeTools} onfocusin={() => (actif = true)} onpointerdown={() => (actif = true)}>
  <div class="msg-gutter">
    {#if !cont && !m.system}<button class="profile-link msg-av" onclick={() => openProfile(m.author.id, serverId)} aria-label="Profil de {nom(m.author.id, m.author.pseudo)}"><Avatar pseudo={m.author.pseudo} userId={m.author.id} {serverId} /></button>{/if}
    {#if m.pinned_at && (cont || m.system)}<span class="pinned" role="img" aria-label="Message épinglé" title="Message épinglé"><Icon name="epingle" size={13} /></span>{/if}
    {#if cont || m.system}<time class="msg-t" datetime={m.created_at} title={fullDate}>{timeOf(m.created_at)}</time>{/if}
  </div>
  <div class="msg-col">
    {#if m.reply_to}
      <button class="reply-ref" onclick={() => jumpTo(m.reply_to!.id)} title="Aller au message">
        <Icon name="repondre" size={14} /><span class="reply-author">{nom(m.reply_to.author.id, m.reply_to.author.pseudo)}</span><span class="reply-text">{serverId && blocages.a(m.reply_to.author.id) ? 'Message d’une personne bloquée' : apercuCitation(m.reply_to.content)}</span>
      </button>
    {/if}
    {#if !cont && !m.system}
      <div class="msg-head">
        <button class="profile-link msg-author" style:color={authorColor} onclick={() => openProfile(m.author.id, serverId)}>{nom(m.author.id, m.author.pseudo)}</button>
        {#if isBot(m.author.id)}<RoleBadge kind="bot" />{/if}
        <BadgeInline userId={m.author.id} />
        {#if m.pinned_at}<span class="pinned" role="img" aria-label="Message épinglé" title="Message épinglé"><Icon name="epingle" size={13} /></span>{/if}
        <time class="msg-time" datetime={m.created_at} title={fullDate}>{timeOf(m.created_at)}</time>
      </div>
    {/if}

    {#if editing}
      <div class="edit-box" role="group" aria-label="Correction du message"
        ondragover={(e) => { if (e.dataTransfer?.types.includes('Files')) { e.preventDefault(); glisse = true } }}
        ondragleave={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node)) glisse = false }}
        ondrop={(e) => { glisse = false; if (!e.dataTransfer?.files.length) return; e.preventDefault(); void attach?.add(e.dataTransfer.files) }}>
        <EditAttachments bind:this={attach} bind:items {glisse} canAttach={app.canConv(convKey, 'attach_files')} />
        <textarea class="plbls-textarea" rows="1" bind:this={champ} enterkeyhint={auDoigt() ? 'enter' : 'done'} bind:value={draft} onkeydown={editKey} onpaste={editPaste} aria-label="Modifier le message"></textarea>
        {#if tropLong(draft, app.maximums.message_length)}<p class="edit-empty" role="alert">Message trop long : {app.maximums.message_length.toLocaleString('fr-FR')} signes au plus.</p>{/if}
        {#if proposeDelete}
          <p class="edit-empty">Un message ne peut pas être vide. <button class="v-btn sm sec" onclick={() => { finirCorrection(); proposeDelete = false; void remove() }}>Supprimer le message</button></p>
        {/if}
        <div class="edit-actions">
          {#if app.canConv(convKey, 'attach_files')}<BoutonFichier label="Joindre un fichier" class="sm" multiple onfichiers={(f) => void attach?.add(f)} />{/if}
          <button class="v-btn sm" disabled={uploading} onclick={saveEdit}>Enregistrer</button>
          <button class="v-btn sm sec" onclick={finirCorrection}>Annuler</button>
          <span class="edit-hint"><kbd class="v-kbd">Entrée</kbd> pour valider · <kbd class="v-kbd">Échap</kbd> pour annuler</span>
        </div>
      </div>
    {:else if m.poll}
      <PollCard message={m} {convKey} {pseudos} />
    {:else}
      {#if texte}
        <div class="msg-body" bind:this={body} use:spoilers={html}>
          {@html html}
          {#if m.edited_at}<span class="edited" title="Modifié le {new Date(m.edited_at).toLocaleString('fr-FR')}"> (modifié)</span>{/if}
        </div>
      {/if}
      {#if m.attachments.length}
        <div class="attachments">
          {#each m.attachments as a (a.id)}{#if a.kind === 'voice'}<VoiceMessage attachment={a} {mine} />{:else}<AttachmentView attachment={a} />{/if}{/each}
        </div>
      {/if}
      {#if partage && carte}<carte.Carte id={partage.id} message={m.id} onintegre={(v) => (partageIntegre = v)} />{:else if partage}<PartageCard genre={partage.genre} id={partage.id} onintegre={(v) => (partageIntegre = v)} />{:else if link}<LinkCard url={link} message={m.id} onintegre={(v) => (lienIntegre = v)} />{/if}
    {/if}

    {#if m.reactions.length || readers.length}
      <div class="msg-foot">
        {#if m.reactions.length}
          <div class="reactions">
            {#each m.reactions as r (r.emoji)}
              <button class="react" class:me={r.me} onclick={() => react(r.emoji)} oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation(); who = r.emoji }} title={reactionTitle(r, app.meId, nom)} aria-pressed={r.me} aria-label="{r.emoji} {r.count}">{@render emo(r.emoji)} {r.count}</button>
            {/each}
            {#if canReact}<button class="react-add" data-picker onclick={togglePicker} aria-label="Ajouter une réaction" aria-expanded={picker} title="Ajouter une réaction"><Icon name="sourire" size={15} /></button>{/if}
            {#if whoReaction}
              <div class="v-menu msg-pop" use:popupAt use:fermeDehors={{ fermer: () => (who = null) }}>
                <div class="v-seg msg-pop-tabs">
                  {#each m.reactions as r (r.emoji)}<button class:on={r.emoji === who} aria-pressed={r.emoji === who} onclick={() => (who = r.emoji)}>{@render emo(r.emoji)} {r.count}</button>{/each}
                </div>
                {#each whoReaction.users as u (u.id)}<div class="v-mi msg-pop-who"><Avatar pseudo={u.pseudo} userId={u.id} {serverId} size="sm" />{u.id === app.meId ? 'Toi' : nom(u.id, u.pseudo)}</div>{/each}
                <div class="v-sep"></div>
                <button class="v-mi" onclick={() => (who = null)}>Fermer</button>
              </div>
            {/if}
          </div>
        {/if}
        {#if readers.length}
          <div class="readers">
            <button class="readers-btn" onclick={() => (seen = !seen)} title={readTitle} aria-label="Vu par {readers.map((r) => nom(r.user_id, r.pseudo)).join(', ')}" aria-expanded={seen}>
              {#each readers.slice(0, MAX_READERS) as r (r.user_id)}<Avatar pseudo={r.pseudo} userId={r.user_id} {serverId} />{/each}
              {#if readers.length > MAX_READERS}<span class="readers-more">+{readers.length - MAX_READERS}</span>{/if}
            </button>
            {#if seen}
              <div class="v-menu msg-pop" use:popupAt use:fermeDehors={{ fermer: () => (seen = false), garder: '.readers-btn' }}>
                <div class="v-mh">Vu par</div>
                {#each readers as r (r.user_id)}<div class="v-mi msg-pop-who"><Avatar pseudo={r.pseudo} userId={r.user_id} {serverId} size="sm" /><span class="grow">{nom(r.user_id, r.pseudo)}</span><span class="v-mono v-mute2">{timeOf(r.read_at)}</span></div>{/each}
                <div class="v-sep"></div>
                <button class="v-mi" onclick={() => (seen = false)}>Fermer</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if !editing && actif}
    <div class="msg-tools" class:below role="toolbar" aria-label="Actions sur le message">
      {#if canReact}
        {#each QUICK_REACTIONS.slice(0, 3) as e}<button class="v-ib sm msg-tool" onclick={() => react(e)} aria-label="Réagir avec {e}" title="Réagir avec {e}">{e}</button>{/each}
        <span class="msg-tools-sep" aria-hidden="true"></span>
      {/if}
      <BoutonIcone icone="repondre" label="Répondre" taille="sm" tailleIcone={16} class="msg-tool" onclick={() => app.repondre(convKey, m)} />
      {#if canPin}<BoutonIcone icone="epingle" label={m.pinned_at ? 'Désépingler' : 'Épingler'} taille="sm" tailleIcone={16} class="msg-tool" onclick={togglePin} actif={!!m.pinned_at} />{/if}
      {#if canReact}<BoutonIcone icone="sourire" label="Plus de réactions" taille="sm" tailleIcone={16} class="msg-tool" data-picker onclick={togglePicker} aria-expanded={picker} />{/if}
      {#if mine}<BoutonIcone icone="crayon" label="Modifier" taille="sm" tailleIcone={16} class="msg-tool" onclick={startEdit} />{/if}
      {#if canRemove}<BoutonIcone icone="corbeille" label="Supprimer" taille="sm" tailleIcone={16} class="msg-tool msg-tool-dgr" onclick={remove} />{/if}
      {#if !m.system}<BoutonIcone icone="plus3" label="Plus d'actions" taille="sm" tailleIcone={16} class="msg-tool" onclick={moreActions} aria-haspopup="menu" />{/if}
    </div>
  {/if}
  {#if picker}
    <div class="msg-picker" use:nearPicker>
      <EmojiPicker onpick={(e, keep) => void react(e, keep)} onclose={closePicker} recherche={!pickerAuDoigt} />
    </div>
  {/if}
</article>
{/if}

{#snippet emo(e: string)}
  {@const c = customReaction(e)}
  {#if c && emojis.src(c.id)}<img class="react-img" src={emojis.src(c.id)} alt={e} />{:else}{e}{/if}
{/snippet}
