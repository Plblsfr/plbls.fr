<script lang="ts">
  import { Icon, Alerte, BoutonIcone, Bouton, Interrupteur, menuFrom, type MenuItem } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { api } from '../lib/api'
  import { app } from '../lib/store.svelte'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { music } from '../blocks/musique/music.svelte'
  import { clock, coverUrl } from '../blocks/musique/music'
  import { expectedPosition, lastAction } from '../blocks/regarder-ensemble/watch'
  import type { Cmd } from '../blocks/regarder-ensemble/watchsync'
  import RechercheMorceau from '../blocks/musique/RechercheMorceau.svelte'
  import Suggestions from '../blocks/musique/Suggestions.svelte'
  import Avatar from './Avatar.svelte'

  let { channelId, serverId, people }: { channelId: string; serverId?: string; people: { user_id: string; pseudo: string }[] } = $props()

  const s = $derived(app.music[channelId]?.state)
  const meta = $derived(s?.meta)
  const canDrive = $derived(!!s && (!s.host_only || s.host === app.meId))
  const isHost = $derived(s?.host === app.meId)
  const fail = (e: unknown) => notify.error(e, 'Action impossible')
  const act = (a: string, b: { position?: number; rev?: number } = {}) => void api.watchAction(channelId, a, b, 'music').catch(fail)
  // les commandes de lecture passent par le moteur de synchronisation (comme « Regarder ensemble »), jamais directement par l'API
  const command = (c: Cmd) => (music.player ? music.player.command(c) : act(c.action, { position: c.position }))

  let now = $state(Date.now())
  onMount(() => { const t = setInterval(() => (now = Date.now()), 250); return () => clearInterval(t) })
  const total = $derived(meta?.duration || Math.round(music.player?.duration ?? 0))
  const pos = $derived(s ? Math.min(expectedPosition(s, app.music[channelId]?.offset ?? 0, now), total || Infinity) : 0)
  // pendant le glisser, la position visée est affichée sans être appliquée ; un clic ou la fin du glisser envoie un seul « se déplacer »
  let drag = $state<number | null>(null)

  async function ajouter(lien: string): Promise<boolean> {
    try {
      await api.watchEnqueue(channelId, lien, 'music')
      if (!queueOpen) notify.ok('Ajouté à la file d’attente.')
      return true
    } catch (err) {
      fail(err)
      return false
    }
  }

  // glisser-déposer de la file (les boutons monter/descendre restent pour le clavier)
  let dragFrom = $state<number | null>(null)
  function drop(to: number) {
    const from = dragFrom
    dragFrom = null
    if (from === null || from === to) return
    const ids = s!.queue.map((q) => q.id)
    ids.splice(to, 0, ...ids.splice(from, 1))
    void api.watchReorder(channelId, ids, 'music').catch(fail)
  }
  const cycle = { '': 'one', one: 'all', all: '' } as const
  function move(i: number, d: number) {
    const ids = s!.queue.map((q) => q.id)
    ;[ids[i], ids[i + d]] = [ids[i + d], ids[i]]
    void api.watchReorder(channelId, ids, 'music').catch(fail)
  }
  let queueOpen = $state(false)
  const prevItem = $derived(s?.history[s.history.length - 1])
  const nextItem = $derived(s?.queue[0])
  // sens du glissement : vers l'arrière quand l'historique raccourcit (précédent)
  let lastHist = 0
  let lastDir = 1
  const dir = $derived.by(() => {
    const n = s?.history.length ?? 0
    lastDir = n < lastHist ? -1 : n > lastHist ? 1 : lastDir
    lastHist = n
    return lastDir
  })
  let largeur = $state(0)
  const etroit = $derived(largeur > 0 && largeur < 620)
  const REPETE = { '': 'Répéter : non', one: 'Répéter : le morceau', all: 'Répéter : toute la file' } as const
  const repeter = () => void api.watchRepeat(channelId, cycle[s!.repeat], 'music').catch(fail)
  const enchainer = (v: boolean) => void api.musicAuto(channelId, v).catch(fail)
  const arreter = () => void api.watchStop(channelId, 'music').catch(fail)
  function options(e: MouseEvent) {
    if (!s) return
    const menu: MenuItem[] = [{ label: 'Volume, pour toi seul', curseur: { valeur: prefs.musicVolume, min: 0, max: 100, pas: 5, unite: ' %', onchange: volume } }]
    if (canDrive) menu.push({ label: REPETE[s.repeat], icone: 'repeat', run: repeter })
    if (canDrive && s.queue.length > 1) menu.push({ label: 'Mélanger la file', icone: 'shuffle', run: () => act('shuffle') })
    if (canDrive) menu.push({ label: 'Lecture auto', icone: 'play', checked: !!s.auto, run: () => enchainer(!s!.auto) })
    if (isHost) menu.push({ label: "Seul l'hôte pilote", icone: 'couronne', checked: s.host_only, run: () => void api.watchHostOnly(channelId, !s.host_only, 'music').catch(fail) })
    if (canDrive) menu.push({ label: 'Arrêter la musique', icone: 'x', danger: true, sep: true, run: arreter })
    menuFrom(e.currentTarget as Element, menu, true)
  }
  function volume(v: number) {
    prefs.musicVolume = v
    prefs.save()
    music.player?.setVolume(v)
  }
</script>

{#if s && meta}
  <section class="np" class:etroit aria-label="En cours de lecture" bind:clientWidth={largeur}>
    <div class="np-rail" style="--dir: {dir}">
        <div class="np-side">
        {#key s.video}{#if prevItem}
          <button class="np-side-cover" disabled={!canDrive} onclick={() => act('previous')} title="{prevItem.meta?.title ?? 'Précédent'}{prevItem.meta?.artist ? ' · ' + prevItem.meta.artist : ''}" aria-label="Morceau précédent : {prevItem.meta?.title ?? ''}">
            {#if prevItem.meta && coverUrl(prevItem.meta)}<img src={coverUrl(prevItem.meta)} alt="" />{/if}
          </button>
        {:else}<span class="np-side-cover np-empty" aria-hidden="true"></span>{/if}{/key}
        <span class="np-side-title v-ell">{prevItem?.meta?.title ?? ''}</span>
        </div>
        <div class="np-slot" bind:this={music.slot} aria-label="Lecteur YouTube : {meta.title}"></div>
        <div class="np-side">
        {#key s.video}{#if nextItem}
          <button class="np-side-cover" disabled={!canDrive} onclick={() => act('ended', { rev: s.rev })} title="{nextItem.meta?.title ?? 'Suivant'}{nextItem.meta?.artist ? ' · ' + nextItem.meta.artist : ''}" aria-label="Morceau suivant : {nextItem.meta?.title ?? ''}">
            {#if nextItem.meta && coverUrl(nextItem.meta)}<img src={coverUrl(nextItem.meta)} alt="" />{/if}
          </button>
        {:else}<span class="np-side-cover np-empty" aria-hidden="true"></span>{/if}{/key}
        <span class="np-side-title v-ell">{nextItem?.meta?.title ?? ''}</span>
        </div>
    </div>
    {#if music.player?.error}
      <Alerte ton="danger">{music.player.error}</Alerte>
    {:else if music.player?.blocked}
      <Bouton class="np-unmute" onclick={() => music.player?.resume()}><Icon name="volume" size={18} /> Activer le son</Bouton>
    {/if}
    <div class="np-info">
      <h2 class="v-ell" title={meta.title}>{meta.title}</h2>
      <p class="v-ell">{[meta.artist, meta.album].filter(Boolean).join(' · ')}</p>
    </div>

    <div class="np-progress row">
      <span class="small np-time">{clock(drag ?? pos) || '0:00'}</span>
      <input type="range" class="np-scrub grow" style="--p:{total ? Math.min(100, ((drag ?? pos) / total) * 100) : 0}%" min="0" max={total || 1} step="1" value={drag ?? pos} disabled={!canDrive || !total} aria-label="Position dans le morceau"
        oninput={(e) => (drag = Number(e.currentTarget.value))}
        onchange={(e) => { command({ action: 'seek', position: Number(e.currentTarget.value) }); drag = null }} />
      <span class="small np-time">{clock(total) || '0:00'}</span>
    </div>
    <div class="np-controls row">
      <BoutonIcone icone="next" label="Précédent" tailleIcone={22} class="np-prev" disabled={!canDrive} onclick={() => act('previous')} />
      <button class="v-ib np-play" disabled={!canDrive} onclick={() => command({ action: s.playing ? 'pause' : 'play', position: pos })} aria-label={s.playing ? 'Pause' : 'Lecture'}><Icon name={s.playing ? 'pause' : 'play'} size={26} /></button>
      <BoutonIcone icone="next" label="Suivant" tailleIcone={22} disabled={!canDrive || (!s.queue.length && s.repeat !== 'all')} onclick={() => act('ended', { rev: s.rev })} />
    </div>
    <p class="small np-act" aria-live="polite">{music.player?.suspended ? 'Trop de changements d’un coup : la musique se recale dans quelques secondes.' : lastAction({ ...s, by: app.nomDuPseudo(`c:${channelId}`, s.by) }, true)}</p>

    <div class="np-top row">
      <ul class="np-people small" aria-label="Auditeurs">
        {#each people as p (p.user_id)}
          {@const st = s.ready[p.user_id]}
          <li title="{p.pseudo}{s.host === p.user_id ? ' (hôte)' : ''} : {st === false ? 'en chargement' : st ? 'prêt' : 'en attente'}">
            <span class="np-face"><Avatar pseudo={p.pseudo} userId={p.user_id} {serverId} /><span class="np-state" class:ready={st} class:loading={st === false} aria-hidden="true"></span></span>
            <span class="v-sr">{p.pseudo} : {st === false ? 'en chargement' : st ? 'prêt' : 'en attente'}</span>
          </li>
        {/each}
      </ul>
      {#if etroit}<BoutonIcone icone="more" label="Options de la musique" tailleIcone={20} aria-haspopup="menu" onclick={options} />{:else}<div class="np-bar row">
        <button class="v-ib" class:on={!!s.repeat} aria-pressed={!!s.repeat} disabled={!canDrive} onclick={repeter}
          aria-label={s.repeat === 'one' ? 'Répéter le morceau' : s.repeat === 'all' ? 'Répéter la file' : 'Répétition désactivée'} title="Répétition : {s.repeat === 'one' ? 'le morceau' : s.repeat === 'all' ? 'la file' : 'non'}">
          <Icon name="repeat" size={20} />{#if s.repeat === 'one'}<span class="np-badge">1</span>{/if}
        </button>
        <BoutonIcone icone="shuffle" label="Mélanger la file" tailleIcone={20} disabled={!canDrive || s.queue.length < 2} onclick={() => act('shuffle')} />
        <label class="np-vol row small" title="Volume de la musique (propre à toi)"><Icon name="volume" size={16} />
          <input type="range" min="0" max="100" value={prefs.musicVolume} oninput={(e) => volume(Number(e.currentTarget.value))} aria-label="Volume de la musique (propre à toi)" />
        </label>
        {#if canDrive}
          <Interrupteur checked={!!s.auto} onchange={enchainer} title="Quand la file est vide, un morceau proche s’ajoute tout seul">Lecture auto</Interrupteur>
        {:else if s.auto}<span class="small">Lecture auto</span>{/if}
        {#if isHost}
          <Interrupteur checked={s.host_only} onchange={(v) => void api.watchHostOnly(channelId, v, 'music').catch(fail)}>Seul l'hôte pilote</Interrupteur>
        {:else if s.host_only}<span class="small">Seul l'hôte pilote</span>{/if}
        {#if canDrive}<Bouton variante="contour" compact onclick={arreter}>Arrêter la musique</Bouton>{/if}
      </div>{/if}
      <Bouton variante="contour" compact aria-expanded={queueOpen} onclick={() => (queueOpen = !queueOpen)}>File d'attente ({s.queue.length})</Bouton>
    </div>

    {#if queueOpen}
      {#if s.queue.length}
        <ol class="np-queue np-full">
          {#each s.queue as q, i (q.id)}
            <li class="row" class:dragging={dragFrom === i} draggable={canDrive} ondragstart={() => (dragFrom = i)} ondragend={() => (dragFrom = null)}
              ondragover={(e) => { if (dragFrom !== null) e.preventDefault() }} ondrop={(e) => { e.preventDefault(); drop(i) }}>
              <span class="np-qc">{#if q.meta}<img src={coverUrl(q.meta)} alt="" loading="lazy" />{/if}</span>
              <span class="grow np-q"><span class="v-ell">{q.meta?.title ?? q.video}</span><span class="small v-ell">{q.meta?.artist ?? ''}{q.meta ? ' · ' : ''}{q.by}</span></span>
              {#if q.meta?.duration}<span class="small np-time">{clock(q.meta.duration)}</span>{/if}
              {#if canDrive}
                <button class="v-ib sm" disabled={i === 0} onclick={() => move(i, -1)} aria-label="Monter"><span class="up"><Icon name="chevron" size={14} /></span></button>
                <button class="v-ib sm" disabled={i === s.queue.length - 1} onclick={() => move(i, 1)} aria-label="Descendre"><span class="down"><Icon name="chevron" size={14} /></span></button>
              {/if}
              {#if canDrive || q.by_id === app.meId}<BoutonIcone icone="x" label="Retirer de la file" taille="sm" tailleIcone={14} onclick={() => void api.watchDequeue(channelId, q.id, 'music').catch(fail)} />{/if}
            </li>
          {/each}
        </ol>
      {:else}
        <p class="small np-act">La file est vide : cherche un morceau ci-dessous, ou colle le lien d'un album.</p>
      {/if}
    {/if}

    <div class="np-add">
      <RechercheMorceau action="Ajouter" onchoisir={ajouter} />
      <Suggestions session={s} onchoisir={ajouter} />
    </div>
  </section>
{/if}
