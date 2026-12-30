<script lang="ts">
  import { Icon, Attente, Bouton, EtatVide } from '@plbls/ui-svelte'
  import { tick, onDestroy, onMount, untrack } from 'svelte'
  import { app, idAfter } from '../lib/store.svelte'
  import { continues, dayKey, dayOf, isBot } from '../../../socle/lib/format'
  import { invitation } from '../lib/invitation.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { router } from '../../../socle/lib/route.svelte'
  import { windowOf } from '../lib/virtual'
  import { sousLeBas, suitLeBas } from '../lib/defilement'
  import { lectures } from '../../../socle/lib/place.svelte'
  import { sonde } from '../lib/sonde'
  import type { Message } from '../lib/types'
  import MessageItem from './MessageItem.svelte'
  import EnvoiEnAttente from './EnvoiEnAttente.svelte'
  import { prefs } from '../../../socle/lib/prefs.svelte'

  let { convKey }: { convKey: string } = $props()

  const conv = $derived(app.conv(convKey))
  const envois = $derived(app.envois.de(convKey))
  const seulSur = $derived.by(() => {
    const sid = convKey.startsWith('c:') ? app.channel(convKey.slice(2))?.server.id : undefined
    if (!sid || !app.can(sid, 'create_invites')) return ''
    return app.details[sid]?.members.filter((m) => !isBot(m.id)).length === 1 ? sid : ''
  })
  const pseudos = $derived([...app.pseudosOf(convKey), ...app.groupMentionsOf(convKey)])
  const readers = $derived(app.readers(convKey))

  const nomConv = $derived(convKey.startsWith('c:') ? `#${app.channel(convKey.slice(2))?.channel.name ?? 'ce salon'}` : `ta conversation avec ${app.nomDm(convKey.slice(2)) ?? 'cette personne'}`)

  let el: HTMLElement
  let rowsEl = $state<HTMLElement>()
  let caleEl = $state<HTMLElement>()
  let stick = true

  // Au-delà de VIRTUAL_FROM lignes, seules celles proches de l'écran sont dans le DOM (mémoire et temps de rendu bornés).
  const VIRTUAL_FROM = 150
  const ESTIMATE = 72
  const PRECHARGE = 4
  type Row = { key: string; day?: string; nouveau?: boolean; m?: Message; cont?: boolean }
  let newFrom = $state<string | null>(null)
  let fresh = $state<string | null>(null)
  let failed = $state(false)
  let saute = $state(false)
  const depuis = $derived(app.nouveaux[convKey])
  const nonLu = $derived.by(() => {
    if (!depuis) return null
    if (!saute && conv.hasMore && !conv.messages.some((m) => !idAfter(m.id, depuis.apres))) return { charge: false, id: null }
    return { charge: true, id: conv.messages.find((m) => idAfter(m.id, depuis.apres) && m.author.id !== app.meId)?.id ?? null }
  })
  const marque = $derived(newFrom ?? nonLu?.id ?? null)
  const rows = $derived.by<Row[]>(() => {
    const out: Row[] = []
    conv.messages.forEach((m, i) => {
      const prev = conv.messages[i - 1]
      if (!prev || dayKey(prev.created_at) !== dayKey(m.created_at)) out.push({ key: 'day-' + m.id, day: dayOf(m.created_at) })
      if (m.id === marque) out.push({ key: 'new-' + m.id, nouveau: true })
      out.push({ key: m.id, m, cont: m.id !== marque && continues(prev, m) })
    })
    return out
  })
  const nbNonLus = $derived.by(() => {
    if (!marque) return depuis?.n ?? 0
    const at = conv.messages.findIndex((m) => m.id === marque)
    return conv.messages.slice(at).filter((m) => m.author.id !== app.meId).length
  })
  let nonLuAuDessus = $state(false)
  let loin = $state(false)
  function situerNonLu() {
    if (nonLu && !nonLu.charge) return (nonLuAuDessus = true)
    if (!marque || !el) return (nonLuAuDessus = false)
    const ligne = el.querySelector<HTMLElement>('.newline')
    if (ligne) return (nonLuAuDessus = ligne.getBoundingClientRect().bottom < el.getBoundingClientRect().top)
    nonLuAuDessus = rows.findIndex((r) => r.key === 'new-' + marque) < win.start
  }
  $effect(() => {
    void [marque, nonLu, win.start]
    tick().then(situerNonLu)
  })
  const virtual = $derived(rows.length > VIRTUAL_FROM)
  const heights = new Map<string, number>()
  let scrollTop = $state(0)
  let viewport = $state(800)
  let measured = $state(0) // change quand une hauteur est mesurée : recalcule la fenêtre
  const win = $derived.by(() => {
    void measured
    if (!virtual) return { start: 0, end: rows.length, top: 0, bottom: 0 }
    const offset = caleEl?.offsetTop ?? 0
    return windowOf(rows.map((r) => r.key), (k) => heights.get(k) ?? ESTIMATE, scrollTop - offset, viewport)
  })
  const shown = $derived(rows.slice(win.start, win.end))

  let pending = false
  const ro = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver((entries) => {
    for (const e of entries) heights.set((e.target as HTMLElement).dataset.row!, Math.round(e.borderBoxSize?.[0]?.blockSize ?? e.contentRect.height))
    if (pending) return
    pending = true
    requestAnimationFrame(() => {
      pending = false
      measured++
    })
  })
  /** Mesure la hauteur réelle d'une ligne (uniquement en mode fenêtré). */
  function measure(node: HTMLElement) {
    ro?.observe(node)
    return { destroy: () => ro?.unobserve(node) }
  }
  onDestroy(() => ro?.disconnect())
  $effect(() => {
    // les hauteurs des messages supprimés ne servent plus
    const keys = new Set(rows.map((r) => r.key))
    for (const k of heights.keys()) if (!keys.has(k)) heights.delete(k)
  })

  const natif = typeof CSS !== 'undefined' && CSS.supports('overflow-anchor', 'auto')
  type Repere = { n: Element; cle?: string; y: number; st: number }
  let ancre: Repere | null = null
  function noterAncre() {
    ancre = natif || stick ? null : reperer()
  }
  function reperer(): Repere | null {
    if (!rowsEl?.children.length) return null
    const haut = el.getBoundingClientRect().top
    const enfants = rowsEl.children
    let lo = 0
    let hi = enfants.length - 1
    while (lo < hi) {
      const mi = (lo + hi) >> 1
      if (enfants[mi].getBoundingClientRect().top >= haut) hi = mi
      else lo = mi + 1
    }
    if (lo > 0 && enfants[lo].getBoundingClientRect().top >= el.getBoundingClientRect().bottom) lo--
    while (lo < enfants.length - 1 && enfants[lo].matches('.day, .newline, [data-row^="day-"], [data-row^="new-"]')) lo++
    const n = enfants[lo] as HTMLElement
    return { n, cle: n.dataset.row ?? n.dataset.id, y: n.getBoundingClientRect().top - haut, st: el.scrollTop }
  }
  function ligne(r: Repere) {
    if (r.n.isConnected || !r.cle) return r.n.isConnected ? r.n : null
    const k = CSS.escape(r.cle)
    return rowsEl?.querySelector(`[data-row="${k}"], [data-id="${k}"]`) ?? null
  }
  function mesurer() {
    if (!rowsEl) return
    const enfants = [...rowsEl.children]
    if (virtual) for (const n of enfants) { if (n instanceof HTMLElement && n.dataset.row) heights.set(n.dataset.row, Math.round(n.getBoundingClientRect().height)) }
    else if (enfants.length === shown.length) shown.forEach((r, i) => heights.set(r.key, Math.round(enfants[i].getBoundingClientRect().height)))
  }
  function retrouver(r: Repere) {
    const n = ligne(r)
    if (n) el.scrollTop += n.getBoundingClientRect().top - el.getBoundingClientRect().top - r.y + el.scrollTop - r.st
  }
  function collerAuBas() {
    if (sousLeBas(el.scrollHeight - el.scrollTop - el.clientHeight)) el.scrollTop = el.scrollHeight
  }
  function tenirAncre() {
    if (!el) return
    if (stick) return collerAuBas()
    if (natif) return
    if (ancre && !ancre.n.isConnected) ancre.n = ligne(ancre) ?? ancre.n
    if (!ancre?.n.isConnected) return noterAncre()
    const d = ancre.n.getBoundingClientRect().top - el.getBoundingClientRect().top - ancre.y + el.scrollTop - ancre.st
    if (Math.abs(d) < 1) return
    const avant = el.scrollTop
    el.scrollTop += d
    ancre.st += el.scrollTop - avant
  }

  let premiere: string | undefined
  $effect.pre(() => {
    const debut = rows.find((r) => r.m)?.key
    const avant = premiere
    premiere = debut
    if (!avant || avant === debut) return
    const at = rows.findIndex((r) => r.key === avant)
    if (at > 0) scrollTop = untrack(() => scrollTop) + rows.slice(0, at).reduce((h, r) => h + (heights.get(r.key) ?? ESTIMATE), 0)
  })

  async function older() {
    let repere = null as Repere | null
    try {
      await app.loadOlder(convKey, () => {
        mesurer()
        repere = natif && !stick ? reperer() : null
        if (repere) el.style.overflowAnchor = 'none'
      })
    } catch {
      if (el) el.style.overflowAnchor = 'auto'
      failed = true
      return
    }
    failed = false
    await tick()
    if (!el) return
    mesurer()
    if (repere) {
      retrouver(repere)
      el.style.overflowAnchor = 'auto'
    } else tenirAncre()
    scrollTop = el.scrollTop
  }

  // Appuyer sur du texte déjà sélectionné lance un glisser-déposer natif (curseur interdit) au lieu d'une nouvelle sélection.
  const startSelection = (e: MouseEvent) => { if (e.button === 0 && !(e.target as Element).closest('a, img, video')) getSelection()?.removeAllRanges() }

  onMount(() => { viewport = el.clientHeight })

  let dernier = 0
  let geste = -Infinity
  let barreTenue = false
  const noterGeste = () => (geste = performance.now())
  onMount(() => {
    const barre = (e: PointerEvent) => {
      if (e.target !== el) return
      barreTenue = true
      noterGeste()
    }
    const lacher = (e: Event) => {
      if (e.type === 'blur' && e.target !== window) return
      if (barreTenue) noterGeste()
      barreTenue = false
    }
    const evs = ['wheel', 'touchmove', 'keydown'] as const
    const fin = ['pointerup', 'pointercancel', 'mouseup', 'blur'] as const
    for (const t of evs) el.addEventListener(t, noterGeste, { passive: true })
    el.addEventListener('pointerdown', barre, { passive: true })
    for (const t of fin) window.addEventListener(t, lacher, true)
    return () => {
      for (const t of evs) el.removeEventListener(t, noterGeste)
      el.removeEventListener('pointerdown', barre)
      for (const t of fin) window.removeEventListener(t, lacher, true)
    }
  })
  let noteLecture: ReturnType<typeof setTimeout> | undefined
  function retenirLecture() {
    noteLecture = undefined
    if (stick) return void lectures.delete(convKey)
    const r = reperer()
    if (r?.cle) lectures.set(convKey, { id: r.cle, y: r.y })
  }
  onDestroy(() => clearTimeout(noteLecture))
  function onscroll() {
    noteLecture ??= setTimeout(retenirLecture, 150)
    if (!stick) tenirAncre()
    const suivait = stick
    stick = !reprise && suitLeBas(stick, dernier, el.scrollTop, el.scrollHeight - el.scrollTop - el.clientHeight, barreTenue || performance.now() - geste < 600)
    if (suivait && stick) collerAuBas()
    dernier = el.scrollTop
    scrollTop = el.scrollTop
    viewport = el.clientHeight
    loin = el.scrollHeight - el.scrollTop - el.clientHeight > el.clientHeight
    noterAncre()
    situerNonLu()
    if (el.scrollTop < (stick ? 160 : el.clientHeight * PRECHARGE) && conv.hasMore && !conv.loading && !failed) void older()
  }

  $effect(() => {
    void [shown, win.top]
    if (!natif) tenirAncre()
  })

  $effect(() => {
    if (!rowsEl || typeof ResizeObserver === 'undefined') return
    const o = new ResizeObserver(tenirAncre)
    o.observe(rowsEl)
    o.observe(el)
    return () => o.disconnect()
  })

  // Nouveau message ou première page : on suit le bas tant que l'utilisateur n'a pas remonté.
  let seen = 0
  let lastId: string | undefined
  let freshTimer: ReturnType<typeof setTimeout> | undefined
  $effect(() => {
    const n = conv.messages.length
    const last = conv.messages.at(-1)
    if (seen > 0 && last && lastId !== undefined && last.id !== lastId) {
      if (last.author.id === app.meId) {
        newFrom = null
        app.oublierNouveaux(convKey)
        stick = true
      } else if (!untrack(() => marque) && (!stick || !document.hasFocus())) newFrom = last.id
      fresh = last.id
      clearTimeout(freshTimer)
      freshTimer = setTimeout(() => (fresh = null), 600)
    }
    lastId = last?.id
    if (stick || seen === 0) tick().then(() => (el.scrollTop = el.scrollHeight))
    if (n > 0) sonde.conversationAffichee()
    seen = n
  })
  onDestroy(() => clearTimeout(freshTimer))
  let enAttente = 0
  $effect(() => {
    const n = envois.length
    if (n > enAttente) stick = true
    enAttente = n
    if (stick) tick().then(() => (el.scrollTop = el.scrollHeight))
  })

  let positionne = false
  let aReprendre = untrack(() => ('messageId' in router.current && router.current.messageId ? undefined : lectures.get(convKey)))
  let reprise = !!aReprendre
  if (reprise) {
    stick = false
    positionne = true
  }
  $effect(() => {
    if (!aReprendre || !conv.loaded) return
    const { id, y } = aReprendre
    aReprendre = undefined
    void untrack(() => reprendre(id, y))
  })
  async function reprendre(id: string, y: number) {
    if (!conv.messages.some((m) => m.id === id)) await app.loadFrom(convKey, id).catch(() => {})
    await tick()
    if (!el) return
    const t = await amener(rows.findIndex((r) => r.m?.id === id), () => el.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`))
    if (t) el.scrollTop += t.getBoundingClientRect().top - el.getBoundingClientRect().top - y
    else allerEnBas()
    reprise = false
  }
  $effect(() => {
    const id = nonLu?.id
    if (positionne || !id || !conv.loaded) return
    positionne = true
    void tick().then(async () => {
      const at = rows.findIndex((r) => r.key === 'new-' + id)
      const ligne = await amener(at, () => el.querySelector<HTMLElement>('.newline'))
      if (!ligne) return
      const y = ligne.getBoundingClientRect().top - el.getBoundingClientRect().top + el.scrollTop
      if (el.scrollHeight - y <= el.clientHeight) {
        el.scrollTop = el.scrollHeight
        return
      }
      stick = false
      el.scrollTop = y
    })
  })

  async function amener(at: number, trouver: () => HTMLElement | null) {
    if (at < 0) return null
    if (virtual) {
      el.scrollTop = (caleEl?.offsetTop ?? 0) + rows.slice(0, at).reduce((h, r) => h + (heights.get(r.key) ?? ESTIMATE), 0) - el.clientHeight / 2
      await tick()
      await new Promise(requestAnimationFrame)
    }
    return trouver()
  }

  async function allerAuNonLu() {
    stick = false
    if (nonLu && !nonLu.charge && depuis) {
      try {
        if (!(await app.loadAfter(convKey, depuis.apres))) return notify.info('Trop de messages non lus pour remonter jusqu\'au premier.')
      } catch (e) { return notify.error(e, "Impossible de charger l'historique") }
      saute = true
      await tick()
    }
    if (!marque) return
    const ligne = await amener(rows.findIndex((r) => r.key === 'new-' + marque), () => el.querySelector<HTMLElement>('.newline'))
    ligne?.scrollIntoView({ block: 'start' })
    situerNonLu()
  }

  function allerEnBas() {
    stick = true
    el.scrollTop = el.scrollHeight
  }

  function marquerLu() {
    newFrom = null
    app.oublierNouveaux(convKey)
  }

  /** Adresse d'une notification ou d'un résultat de recherche (« …/<message> ») : charge l'historique jusqu'au message, s'y place et le met en évidence. */
  async function goTo(id: string, base: string) {
    router.remplacer(base)
    await allerA(id)
  }

  async function allerA(id: string) {
    stick = false
    if (!conv.messages.some((m) => m.id === id)) {
      try { await app.loadFrom(convKey, id) } catch (e) { return notify.error(e, "Impossible de charger l'historique") }
      await tick()
    }
    const at = rows.findIndex((r) => r.m?.id === id)
    if (at < 0) return notify.info("Ce message n'existe plus ou n'est plus accessible.")
    const t = await amener(at, () => el.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`))
    if (!t) return
    t.scrollIntoView({ block: 'center' })
    t.classList.add('flash')
    setTimeout(() => t.classList.remove('flash'), 2500)
  }
  $effect(() => {
    const r = router.current
    if (!conv.loaded || (r.name !== 'channel' && r.name !== 'dm') || !r.messageId) return
    void goTo(r.messageId, untrack(() => router.adresse).split('/').slice(0, r.name === 'dm' ? 3 : 4).join('/'))
  })
</script>

{#snippet item(r: Row)}
  {#if r.m}<MessageItem message={r.m} cont={r.cont!} {pseudos} {convKey} readers={readers[r.m.id]} fresh={r.m.id === fresh} aller={allerA} />
  {:else if r.nouveau}<div class="newline" role="separator" aria-label="Nouveaux messages"><span>Nouveaux messages</span></div>
  {:else}<div class="day" role="separator" aria-label={r.day}><span>{r.day}</span></div>{/if}
{/snippet}

<div class="messages" class:bulles={prefs.density !== 'compacte'} style:overflow-anchor={natif ? 'auto' : 'none'} bind:this={el} {onscroll} onmousedowncapture={startSelection} role="log" aria-live="polite" aria-label="Messages">
  {#if conv.echec === 'refus'}
    <EtatVide icone="cadenas" titre="Conversation introuvable" texte="Elle a été supprimée, ou tu n’y as plus accès." />
  {:else if !conv.loaded && conv.messages.length === 0}
    <Attente titre="Cette conversation n’a pas pu être chargée" erreur={conv.echec && 'Tes messages ne sont pas perdus. Ils reviennent ici dès que ça répond.'} reessayer={() => app.rouvrir(convKey)}>
      <div class="skel-list" role="status" aria-label="Chargement des messages">
        {#each [60, 85, 40, 70] as w}<div class="skel-msg"><span class="skel-av v-sk"></span><span class="skel-lines"><span class="skel-line v-sk" style:width="{Math.round(w / 3)}%"></span><span class="skel-line v-sk" style:width="{w}%"></span></span></div>{/each}
      </div>
    </Attente>
  {:else}
    {#if nonLuAuDessus && nbNonLus > 0}
      <div class="nonlu-barre"><div class="nonlu-barre-in" role="status">
        <button class="nonlu-aller" onclick={allerAuNonLu}>{nbNonLus > 100 ? 'Plus de 100' : nbNonLus} nouveau{nbNonLus > 1 ? 'x' : ''} message{nbNonLus > 1 ? 's' : ''} · Aller au premier non lu</button>
        <button class="nonlu-lu" onclick={marquerLu}>Marquer comme lu</button>
      </div></div>
    {/if}
    {#if failed}
      <Attente class="thread-alert" erreur="Les messages plus anciens n’ont pas pu être chargés." reessayer={older} />
    {:else if conv.hasMore}
      <div class="thread-more"><button class="v-btn sm ghost" onclick={older} disabled={conv.loading}>Charger les messages précédents</button></div>
    {:else if conv.loaded}
      <div class="thread-start"><span class="thread-start-icon" aria-hidden="true"><Icon name="bulle" size={22} /></span><p class="thread-start-title">C’est le début de {nomConv}</p>{#if !conv.messages.length && app.canConv(convKey, 'send_messages')}<p class="v-note">Écris le premier message.</p>{/if}</div>
      {#if !conv.messages.length && seulSur}<EtatVide class="thread-seul" icone="gens" titre="Tu es seul ici pour l’instant">{#snippet action()}<Bouton icone="plus" onclick={() => (invitation.sid = seulSur)}>Inviter des gens</Bouton>{/snippet}</EtatVide>{/if}
    {/if}
    <div class="cale" bind:this={caleEl} style:height="{win.top}px"></div>
    <div bind:this={rowsEl}>
      {#each shown as r (r.key)}
        {#if virtual}
          <div data-row={r.key} use:measure>{@render item(r)}</div>
        {:else}
          {@render item(r)}
        {/if}
      {/each}
    </div>
    <div class="cale" style:height="{win.bottom}px"></div>
    {#if envois.length}<div aria-live="off">{#each envois as e (e.id)}<EnvoiEnAttente envoi={e} {pseudos} />{/each}</div>{/if}
    {#if loin}<div class="bas-barre"><Bouton variante="contour" compact icone="bas" onclick={allerEnBas}>Revenir aux derniers messages</Bouton></div>{/if}
  {/if}
</div>
