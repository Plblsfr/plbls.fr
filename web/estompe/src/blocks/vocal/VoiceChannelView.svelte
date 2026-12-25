<script lang="ts">
  import { Attente, Icon, Modal, Alerte, BoutonIcone, Bouton, menuFrom, pluriel, surcoucheOuverte, type MenuItem } from '@plbls/ui-svelte'
  import { onDestroy } from 'svelte'
  import { app } from '../../lib/store.svelte'
  import { voice } from './voice.svelte'
  import { buildItems, gridDims, type StageItem } from './stage'
  import type { Channel, SessionKind } from '../../lib/types'
  import Avatar from '../../components/Avatar.svelte'
  import { openProfile } from '../../lib/profile.svelte'
  import WatchTogether from '../regarder-ensemble/WatchTogether.svelte'
  import FilmNoAccess from '../../sections/entracte/FilmNoAccess.svelte'
  import Draw2Gether from '../draw2gether/Draw2Gether.svelte'
  import { draw, entrerDansLaPartie, quitterPartie } from '../draw2gether/draw.svelte'
  import RechercheMorceau from '../musique/RechercheMorceau.svelte'
  import Inviter from '../../components/Inviter.svelte'
  import { activites, menuEnsemble } from './ensemble'
  import NowPlaying from '../../components/NowPlaying.svelte'
  import { api } from '../../lib/api'
  import { notify } from '../../lib/ui'
  import StageTile from './StageTile.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import VoiceControls from './VoiceControls.svelte'
  import VoiceAlerte from './VoiceAlerte.svelte'
  import { fermableParRetour } from '../../lib/retour'

  let { channel, onmenu }: { channel: Channel; onmenu: () => void } = $props()

  const serverId = $derived(app.channel(channel.id)?.server.id)
  const here = $derived(voice.channelId === channel.id && voice.state !== 'idle')
  const parle = $derived(app.can(serverId, 'speak', channel.id))
  const recommencer = async () => { const muet = voice.muted; await voice.leave(); void voice.join(channel.id, { muet }) }
  const connecting = $derived(voice.channelId === channel.id && voice.state === 'connecting')
  const people = $derived.by(() => {
    const list = (app.voice[channel.id] ?? []).filter((p) => !p.user_id.endsWith('#screen')) // participant du partage natif : pas une personne en plus
    // soi-même est affiché dès la connexion, avant que le serveur ne l'ait ajouté à la liste
    const tous = here && !list.some((p) => p.user_id === app.meId) ? [{ user_id: app.meId, pseudo: app.pseudo }, ...list] : list
    return tous.map((p) => ({ ...p, pseudo: app.nomDe(p.user_id, p.pseudo, serverId) }))
  })
  const items = $derived(buildItems(people, here ? voice.tiles : []))

  const cinema = $derived(channel.kind === 'cinema')
  const watchKind = $derived<SessionKind>(cinema ? 'cinema' : 'watch')
  const watching = $derived(here && !!app[watchKind][channel.id])
  const listening = $derived(here && !cinema && !!app.music[channel.id])
  const game = $derived(app.on('draw2gether') && !cinema ? draw.games[channel.id] : undefined)
  const dedans = $derived(!!game?.state.players.some((p) => p.id === app.meId && p.connected))
  const playing = $derived(here && !!game && dedans && !game.hidden)
  const invitation = $derived(here && !!game && !dedans && !game.hidden && game.state.phase !== 'ended' && app.peut('draw2gether.use') ? game.state : null)
  const lanceur = $derived.by(() => {
    const hote = invitation?.players.find((p) => p.id === invitation.host)
    return hote ? app.nomDe(hote.id, hote.pseudo, serverId) : ''
  })
  $effect(() => { if (here && !cinema && app.on('draw2gether')) void draw.load(channel.id) })
  const choix = $derived(voice.vue?.salon === channel.id ? voice.vue.type : 'music')
  const view = $derived<SessionKind>(listening && (!watching || choix === 'music') ? 'music' : 'watch')
  let startOpen = $state<SessionKind | null>(null)
  let startLink = $state('')
  async function lancer(kind: SessionKind, lien: string): Promise<boolean> {
    try {
      await api.watchStart(channel.id, lien, undefined, kind)
      voice.vue = { salon: channel.id, type: kind }
      startOpen = null
      startLink = ''
      return true
    } catch (err) {
      notify.error(err, kind === 'music' ? 'Impossible de lancer la musique' : 'Impossible de lancer la vidéo')
      return false
    }
  }
  const lancerVideo = (e: Event) => { e.preventDefault(); void lancer('watch', startLink.trim()) }

  let largeur = $state(0)
  const large = $derived(largeur >= 760)
  const autreVue = $derived(watching && listening && !playing ? (view === 'music' ? { nom: 'Afficher la vidéo', icone: 'tele' as const, type: watchKind } : { nom: 'Afficher la musique', icone: 'note' as const, type: 'music' as const }) : null)
  const montrer = (type: SessionKind) => (voice.vue = { salon: channel.id, type })
  const ensemble = $derived({
    regarde: watching, ecoute: listening, dessine: playing,
    peutDessiner: app.on('draw2gether') && app.peut('draw2gether.use'),
    peutPartager: app.can(serverId, 'share_screen', channel.id),
    sansPartage: typeof navigator !== 'undefined' && !navigator.mediaDevices?.getDisplayMedia,
    lancer: (type: 'watch' | 'music') => (startOpen = type),
    dessiner: () => void entrerDansLaPartie(channel.id),
  })
  const menu = $derived<MenuItem[]>([...(autreVue ? [{ label: autreVue.nom, icone: autreVue.icone, run: () => montrer(autreVue.type) }] : []), ...menuEnsemble(ensemble)])

  const peutInviter = $derived(app.can(serverId, 'create_invites'))
  let inviter = $state(false)

  let dismissed = $state<string | null>(null)
  const focus = $derived<StageItem | undefined>(
    items.find((i) => i.tile && i.tile.sid === voice.pinned) ?? items.find((i) => i.tile?.screen && i.tile.track && i.key !== dismissed),
  )
  const strip = $derived(focus ? items.filter((i) => i.key !== focus.key) : [])
  $effect(() => { if (dismissed && !items.some((i) => i.key === dismissed)) dismissed = null })

  function pin(i: StageItem) {
    if (focus?.key === i.key) {
      if (voice.pinned === i.tile?.sid) voice.pinned = null
      else dismissed = i.key
    } else {
      voice.pinned = i.tile?.sid ?? null
      dismissed = null
    }
  }

  const watchers = $derived(voice.watchers[items.find((i) => i.userId === app.meId && i.tile?.screen)?.tile?.sid ?? '']?.length ?? 0)

  const dims = $derived(gridDims(items.length))
  const dimsNarrow = $derived(gridDims(items.length, true))

  let theater = $state(false)
  $effect(() => { if (theater) return fermableParRetour(() => (theater = false)) })
  function basculer() {
    theater = !theater
    if (theater) void document.documentElement.requestFullscreen?.().catch(() => {})
  }
  $effect(() => {
    if (voice.grand !== channel.id || !watching) return
    voice.grand = null
    montrer(watchKind)
    theater = true
  })
  $effect(() => {
    document.documentElement.toggleAttribute('data-theater', theater && here)
    if (!(theater && here) && document.fullscreenElement) void document.exitFullscreen().catch(() => {})
  })
  $effect(() => {
    const exit = () => { if (!document.fullscreenElement) theater = false }
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || surcoucheOuverte()) return
      if (theater) theater = false
      else if (playing) void quitterPartie(channel.id)
    }
    document.addEventListener('fullscreenchange', exit)
    addEventListener('keydown', esc)
    return () => { document.removeEventListener('fullscreenchange', exit); removeEventListener('keydown', esc) }
  })
  onDestroy(() => document.documentElement.removeAttribute('data-theater'))
</script>

<header class="main-head vc-head" bind:clientWidth={largeur}>
  <BoutonIcone icone="menu" label="Menu" nonLus={app.totalNotifs} class="burger" onclick={onmenu} />
  <div class="main-head-t main-head-t--etat">
    <h1 class="v-ell">{channel.name}</h1>
    <span class="vc-sujet v-ell" title="10 personnes au plus">{[people.length ? pluriel(people.length, 'personne') : 'Personne pour le moment', app.channel(channel.id)?.server.name].filter(Boolean).join(' · ')}</span>
  </div>
  {#if here && !connecting}
    <span class="vc-acts">
      {#if cinema}
        {#if !watching && focus && app.movies}<a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.films()}><Icon name="film" size={16} />Choisir un film</a>{/if}
      {:else if large}
        {#if autreVue}<Bouton variante="contour" compact icone={autreVue.icone} onclick={() => montrer(autreVue.type)}>{autreVue.nom}</Bouton>{/if}
        {#each activites(ensemble) as a (a.cle)}<Bouton variante="contour" compact icone={a.icone} title={a.aide} onclick={a.run}>{a.nom}</Bouton>{/each}
      {:else if menu.length}
        <Bouton variante="contour" compact icone="gens" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menu)}>Faire ensemble</Bouton>
      {/if}
      {#if !(watching && view !== 'music' && !playing)}<BoutonIcone icone={theater ? 'reduire' : 'agrandir'} label={theater ? 'Réduire' : 'Agrandir'} class="vc-grand" onclick={basculer} />{/if}
    </span>
  {/if}
</header>

{#if invitation}
  <div class="vc-annonce" role="status">
    <Icon name="pinceau" size={18} />
    <span>{invitation.phase === 'lobby' ? `${lanceur || 'Quelqu’un'} lance un dessin.` : 'Une partie de dessin est en cours.'}</span>
    <Bouton variante="rose" compact onclick={() => void entrerDansLaPartie(channel.id)}>Jouer</Bouton>
    <Bouton variante="discret" compact onclick={() => { if (game) game.hidden = true }}>Plus tard</Bouton>
  </div>
{/if}

<div class="stage" class:focus={!!focus || watching || listening || playing} class:dessin={playing} class:activite={playing || watching || listening}>
  {#if here && !connecting}
    {#if playing || watching || listening}
      <div class="stage-main">{#if playing}<Draw2Gether channelId={channel.id} serverId={serverId ?? ""} />{:else if view === 'music'}<NowPlaying channelId={channel.id} {serverId} {people} />{:else if cinema && !app.movies}<FilmNoAccess channelId={channel.id} roomName={channel.name} {people} />{:else}<WatchTogether channelId={channel.id} {people} kind={watchKind} {theater} ontheater={basculer} />{/if}</div>
      <ul class="participants stage-strip">
        {#each items as it (it.key)}<StageTile item={it} {serverId} self={it.userId === app.meId} onpin={() => pin(it)} />{/each}
      </ul>
    {:else if focus}
      <ul class="participants stage-main">
        <StageTile item={focus} {serverId} self={focus.userId === app.meId} big onpin={() => pin(focus)} />
      </ul>
      {#if strip.length}
        <ul class="participants stage-strip">
          {#each strip as it (it.key)}<StageTile item={it} {serverId} self={it.userId === app.meId} onpin={() => pin(it)} />{/each}
        </ul>
      {/if}
    {:else}
      <ul class="participants stage-grid" class:solo={items.length === 1} style="--cols: {dims.cols}; --rows: {dims.rows}; --cols-n: {dimsNarrow.cols}; --rows-n: {dimsNarrow.rows}">
        {#each items as it (it.key)}<StageTile item={it} {serverId} self={it.userId === app.meId} onpin={() => pin(it)} />{/each}
      </ul>
      {#if cinema || people.length === 1}
        <div class="stage-vide">
          {#if cinema}<p><strong>Aucun film en cours.</strong>{#if app.movies}{' '}Celui que tu choisis se lance ici, pour tout le salon.{/if}</p>{/if}
          {#if people.length === 1}<p>Il n'y a que toi pour le moment.</p>{/if}
          <div class="stage-vide-actions">
            {#if cinema && app.movies}<a class="plbls-button v-rose" href={hrefs.films()}><Icon name="film" size={16} />Choisir un film</a>{/if}
            {#if peutInviter && people.length === 1}<Bouton variante="contour" icone="plus" onclick={() => (inviter = true)}>Inviter</Bouton>{/if}
          </div>
        </div>
      {/if}
    {/if}
    {#if voice.screen}
      <div class="share-banner" role="status">
        <span class="share-banner-ic"><Icon name="ecran" size={16} /></span>
        <strong>Tu partages ton écran</strong>
        <span class="v-mono share-banner-n">{watchers} spectateur{watchers > 1 ? 's' : ''}</span>
        <Bouton variante="contour" compact onclick={() => void voice.restartScreen()}>Partager autre chose</Bouton>
        <Bouton compact danger onclick={() => voice.requestScreen()}>Arrêter</Bouton>
      </div>
    {/if}
    <VoiceAlerte />
    {#if !(theater && watching && view === 'watch' && !playing)}<div class="theater-bar">
      <VoiceControls />
      {#if theater}<button class="theater-exit" onclick={() => (theater = false)} aria-label="Réduire" title="Réduire (Échap)"><Icon name="reduire" size={20} /></button>{/if}
    </div>{/if}
  {:else}
    <div class="stage-join">
      {#if people.length}
        <ul class="join-faces" aria-label="Participants">
          {#each people as p (p.user_id)}<li><button class="profile-link" onclick={() => openProfile(p.user_id, serverId)} title="Profil de {p.pseudo}"><Avatar pseudo={p.pseudo} userId={p.user_id} {serverId} size="lg" speaking={!!voice.speaking[p.user_id]} /><span class="join-name">{p.pseudo}</span></button></li>{/each}
        </ul>
      {/if}
      <div class="join-title">
        <h2>{channel.name}</h2>
        <p class="v-mute">{people.length ? `${pluriel(people.length, 'personne')} dans le salon` : 'Personne pour le moment.'}</p>
      </div>
      {#if voice.error && !voice.perdu}<Alerte ton="danger">{voice.error}</Alerte>{/if}
      {#if connecting}
        <Attente texte="Connexion au salon…" reessayer={recommencer} />
        <Bouton variante="contour" onclick={() => void voice.leave()}>Annuler</Bouton>
      {:else if app.can(serverId, 'connect', channel.id)}
        <div class="join-actions">
          <button class="plbls-button v-rose join-go" onclick={() => voice.join(channel.id, { muet: !parle })}><Icon name={cinema ? 'film' : 'vol'} /> Rejoindre le salon</button>
          {#if parle}<Bouton variante="contour" class="join-go" onclick={() => voice.join(channel.id, { muet: true })}><Icon name="micoff" /> Rejoindre micro coupé</Bouton>{/if}
        </div>
      {:else}
        <Alerte ton="attention" icone="cadenas" class="join-deny">Tu n'as pas la permission de rejoindre ce salon vocal.</Alerte>
      {/if}
      <p class="v-note">{parle ? '« Rejoindre le salon » ouvre ton micro : ton appareil te demandera peut-être de l’autoriser.' : 'Tu peux écouter dans ce salon, pas y parler.'}</p>
    </div>
  {/if}
</div>

{#if inviter && serverId}<Inviter {serverId} nom={app.channel(channel.id)?.server.name ?? channel.name} onclose={() => (inviter = false)} />{/if}

{#if startOpen === 'music'}
  <Modal title="Écouter ensemble" onclose={() => (startOpen = null)}>
    <div class="vc-start">
      <p>Choisis un premier morceau : tout le salon l'entend en même temps, et chacun peut en ajouter.</p>
      <RechercheMorceau action="Lancer" focus onchoisir={(lien) => lancer('music', lien)} />
    </div>
  </Modal>
{:else if startOpen}
  <Modal title="Regarder ensemble" onclose={() => (startOpen = null)}>
    <form class="vc-start" onsubmit={lancerVideo}>
      <div class="plbls-field">
        <label class="plbls-field__label" for="vc-lien">Lien de la vidéo</label>
        <input id="vc-lien" class="plbls-input" type="url" inputmode="url" bind:value={startLink} maxlength="2000" placeholder="https://" />
        <p class="plbls-field__aide">YouTube, Twitch, Vimeo, Dailymotion ou l'adresse d'un fichier vidéo. Tout le salon la voit en même temps.</p>
      </div>
      <div class="v-actions">
        <Bouton variante="contour" onclick={() => (startOpen = null)}>Annuler</Bouton>
        <Bouton type="submit" variante="rose" disabled={!startLink.trim()}>Lancer</Bouton>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .vc-sujet { max-width: 100%; font-size: 14px; color: var(--gris); }
  @media (max-width: 400px) {
    .vc-head h1 { display: -webkit-box; overflow: hidden; font-size: 16px; line-height: 1.1; white-space: normal; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; }
    .vc-acts :global(.plbls-button) { padding-inline: 12px; }
    .vc-acts :global(.plbls-button .icon) { display: none; }
  }
  .vc-acts { display: inline-flex; flex: none; align-items: center; gap: 6px; }
  .vc-acts :global(.plbls-button) { white-space: nowrap; text-decoration: none; }
  @media (pointer: coarse) { .vc-acts :global(.plbls-button), .vc-annonce :global(.plbls-button) { min-height: 44px; } }
  @media (max-width: 720px) { .vc-acts :global(.vc-grand) { display: none; } }
  .vc-annonce { display: flex; flex: none; align-items: center; gap: 12px; padding: 8px var(--espace-6); background: var(--rose-doux); color: var(--encre); font-size: 14px; }
  .vc-annonce > span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  @media (max-width: 720px) { .vc-annonce { gap: 4px; padding: 6px 8px 6px 16px; } .vc-annonce > :global(.icon) { display: none; } }
  .stage-vide { display: grid; justify-items: center; gap: 4px; text-align: center; }
  .stage-vide p { margin: 0; }
  .stage-vide-actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; margin-top: 8px; }
  .stage-vide-actions:empty { display: none; }
  .stage-vide-actions a { text-decoration: none; }
  .stage-join { place-self: center; width: min(520px, 100%); display: flex; flex-direction: column; align-items: center; gap: 20px; text-align: center; }
  .join-title { display: grid; gap: 6px; }
  .join-title h2 { margin: 0; font-family: var(--f-titre); font-size: clamp(32px, 6vw, 44px); font-weight: 700; letter-spacing: -0.04em; line-height: 1.05; overflow-wrap: anywhere; }
  .join-title p { margin: 0; }
  .stage-join :global(.v-alert) { width: 100%; text-align: left; margin: 0; }
  :global(.v-alert.join-deny) { align-items: center; }
  .join-actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 12px; }
  .stage-join :global(.join-go) { min-height: 48px; padding-inline: 24px; font-size: 15px; }
  .join-faces { display: flex; flex-wrap: wrap; justify-content: center; gap: 12px; margin: 0; padding: 0; list-style: none; }
  .join-faces li { display: grid; justify-items: center; }
  .join-faces .profile-link { flex-direction: column; gap: 6px; padding: 4px; border-radius: var(--r); }
  .join-faces .profile-link:focus-visible { outline: none; box-shadow: var(--anneau); }
  .join-name { font-size: 13px; color: var(--encre-2); max-width: 96px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vc-start { display: grid; gap: 16px; min-width: min(420px, 80vw); }
  .vc-start p { margin: 0; }
</style>
