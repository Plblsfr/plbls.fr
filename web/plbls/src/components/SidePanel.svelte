<script module lang="ts">
  import { Icon, ctx, menuFrom, BoutonIcone } from '@plbls/ui-svelte'
  import type { MenuItem } from '@plbls/ui-svelte'
  import { logout } from '../../../socle/lib/auth'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { openProfile } from '../../../apps/estompe/lib/profile.svelte'
  import { openSettings } from '../../../socle/lib/settings.svelte'
  import { openReport } from '../signalements/report.svelte'
  import type { Status } from '../../../apps/estompe/lib/types'

  const STATUSES: [Status, string][] = [['online', 'En ligne'], ['idle', 'Absent'], ['dnd', 'Ne pas déranger']]
  export const menuMoi = (serverId: string): MenuItem[] => app.phase === 'sections' ? [
    { label: 'Paramètres', run: () => openSettings() },
    { label: 'Se déconnecter', run: () => logout() },
  ] : [
    ...STATUSES.map(([st, label]) => ({ label, checked: (app.statuses[app.meId] ?? 'online') === st, run: () => void app.setStatus(st).catch((err) => notify.error(err, 'Changement de statut impossible')) })),
    { label: 'Voir mon profil', sep: true, run: () => openProfile(app.meId, serverId) },
    { label: 'Paramètres', run: () => openSettings() },
    { label: 'Signaler un bug', run: () => void openReport() },
    { label: 'Proposer une modification', run: () => router.go(hrefs.atelier()) },
  ]
</script>

<script lang="ts">
  import { draftKeys } from '../../../apps/estompe/lib/drafts.svelte'
  import Watchers from '../../../apps/estompe/blocks/regarder-ensemble/Watchers.svelte'
  import MusicMini from '../../../apps/estompe/blocks/musique/MusicMini.svelte'
  import { participantMenu } from '../../../apps/estompe/lib/volume'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import VoiceTimer from '../../../apps/estompe/components/VoiceTimer.svelte'
  import RoleBadge from '../../../apps/estompe/components/RoleBadge.svelte'
  import { badge, isBot, oldestSince } from '../../../socle/lib/format'
  import { router, hrefs, nomDeRoute } from '../../../socle/lib/route.svelte'
  import { channelKey, dmKey, isVoiceKind } from '../../../apps/estompe/lib/types'
  import { voice } from '../../../apps/estompe/blocks/vocal/voice.svelte'
  import { apercuEcran } from '../../../apps/estompe/blocks/vocal/apercu'
  import ServerIcon from '../../../apps/estompe/components/ServerIcon.svelte'
  import Dock from './Dock.svelte'
  import ServiceNav from '../../../socle/components/ServiceNav.svelte'
  import { ongletsService } from '../lib/ongletsservice'
  import Avatar from '../../../apps/estompe/components/Avatar.svelte'
  import { platform } from '../../../socle/lib/platform'
  import { outranks } from '../../../apps/estompe/lib/roles'
  import { api } from '../../../apps/estompe/lib/api'
  import { choixNotifsServeur, entreeNotifs, niveauNotifs } from '../../../apps/estompe/lib/notifs'
  import { channelMod } from '../../../apps/estompe/lib/moderation.svelte'
  import type { Channel, ChannelKind, ConvKey, DM, VoiceParticipant } from '../../../apps/estompe/lib/types'
  import { channelCreate, openNewChannel } from '../../../apps/estompe/lib/channel-create.svelte'
  import { invitation } from '../../../apps/estompe/lib/invitation.svelte'
  import { videos } from '../../../apps/estompe/blocks/videos/videos.svelte'
  import { sessionPhase, when } from '../../../apps/estompe/blocks/videos/videos'

  let { serverId, activeChannel, onnewdm, onsettings, onserver, integre }: {
    serverId: string
    activeChannel?: string
    onnewdm: () => void
    onsettings: () => void
    onserver: () => void
    integre?: 'service' | 'discussions'
  } = $props()

  const route = $derived(router.page)
  const horsService = $derived(integre === 'discussions')
  const service = $derived(horsService || app.manque(nomDeRoute(route)) ? undefined : ongletsService(route))
  const space = $derived(!horsService && route.name === 'space' ? platform.spaces.find((s) => s.id === route.space) : undefined)
  const detail = $derived(serverId ? app.details[serverId] : undefined)
  const voiceChannel = $derived(voice.channelId ? app.channel(voice.channelId) : null)
  const text = $derived(detail?.channels.filter((c) => c.kind === 'text') ?? [])
  // Les salons cinéma sont des salons vocaux : ils suivent les salons vocaux dans la même section.
  const vocal = $derived(detail?.channels.filter((c) => isVoiceKind(c.kind)) ?? [])
  const vids = $derived(detail?.channels.filter((c) => c.kind === 'videos' || c.kind === 'music') ?? [])
  // Séances à venir de tous les salons de vidéos et de musique du serveur, dans la barre latérale.
  $effect(() => { for (const c of vids) if (!(c.id in videos.boards)) void videos.load(c.id) })
  const upcoming = $derived(vids.flatMap((c) => (videos.boards[c.id]?.sessions ?? []).filter((s) => sessionPhase(s) === 'upcoming' && s.rsvps[app.meId] !== 'no').map((s) => ({ s, c }))).sort((a, b) => Date.parse(a.s.starts_at) - Date.parse(b.s.starts_at)).slice(0, 3))

  const fail = (e: unknown) => notify.error(e, 'Action impossible')
  /** Déplacer ou déconnecter un participant : permissions « Déplacer / Déconnecter des membres » et rang supérieur au sien. */
  const voiceModItems = (c: Channel, userId: string): MenuItem[] => {
    if (!detail || !outranks(detail, app.meId, userId)) return []
    const sid = detail.server.id
    return [
      ...(app.can(sid, 'move_members') ? vocal.filter((o) => o.id !== c.id).map((o) => ({ label: `Déplacer vers « ${o.name} »`, run: () => void api.voiceMove(c.id, userId, o.id).catch(fail) })) : []),
      ...(app.can(sid, 'disconnect_members') ? [{ label: 'Déconnecter du vocal', danger: true, run: () => void api.voiceDisconnect(c.id, userId).catch(fail) }] : []),
    ]
  }
  const menuVocal = (c: Channel, p: VoiceParticipant): MenuItem[] => [
    ...participantMenu({
      self: p.user_id === app.meId, muted: !!prefs.mutedVoice[p.user_id], canModerate: outranks(detail, app.meId, p.user_id), canMute: app.can(serverId, 'mute_members', c.id), canDeafen: app.can(serverId, 'deafen_members', c.id), mod: p,
      setMuted: (m) => voice.setUserMuted(p.user_id, m), volume: { valeur: prefs.volumes[p.user_id] ?? 100, onchange: (v) => voice.setUserVolume(p.user_id, v) }, moderate: (m) => void voice.moderate(c.id, p.user_id, m),
    }),
    ...voiceModItems(c, p.user_id),
  ]
  const ouvrirEcran = (c: Channel, userId: string) => {
    if (detail) router.go(hrefs.channel(detail.server.id, c.id))
    void voice.openScreen(c.id, userId)
  }
  // Glisser un participant sur un autre salon vocal le déplace.
  let dragged = $state<{ from: string; user: string } | null>(null)
  const alaSouris = typeof matchMedia !== 'function' || !matchMedia('(pointer: coarse)').matches
  const canDrag = (c: Channel, userId: string) => alaSouris && !!detail && app.can(detail.server.id, 'move_members') && outranks(detail, app.meId, userId) && vocal.length > 1
  const canCreate = $derived(!!detail && app.can(detail.server.id, 'manage_channels'))
  const createItem = (kind: ChannelKind, after?: string): MenuItem[] => (detail && canCreate ? [{ label: 'Créer un salon', run: () => openNewChannel(detail.server.id, kind, after) }] : [])
  const SECTION: Record<ChannelKind, string> = { text: 'texte', voice: 'vocal', videos: 'vidéos ou musique', music: 'musique', cinema: 'cinéma' }
  let srvBtn = $state<HTMLElement>()
  const serverMenu = (): MenuItem[] => {
    const { id, name } = detail!.server
    return [
      ...(app.can(id, 'create_invites') ? [{ label: 'Inviter des gens', run: () => (invitation.sid = id) }] : []),
      { label: 'Notifications', suite: () => choixNotifsServeur(id, name) },
      ...createItem('text'),
      { label: 'Paramètres du serveur', run: onserver },
    ]
  }
  const marquerLu = (k: ConvKey): MenuItem[] => (app.unread[k] || app.mentionCount(k) ? [{ label: 'Marquer comme lu', run: () => app.readConv(k) }] : [])
  const channelMenu = (c: Channel): MenuItem[] => [
    ...marquerLu(channelKey(c.id)),
    ...(isVoiceKind(c.kind) ? [] : entreeNotifs(channelKey(c.id))),
    ...copy('Copier le nom du salon', c.name),
    ...createItem(c.kind, c.id),
    ...(detail && !isVoiceKind(c.kind) && (app.can(detail.server.id, 'manage_channels') || app.can(detail.server.id, 'manage_messages', c.id)) ? [{ label: 'Modération du salon…', run: () => (channelMod.at = { serverId: detail.server.id, channelId: c.id }) }] : []),
  ]

  const dmMenu = (d: DM): MenuItem[] => [
    ...marquerLu(dmKey(d.id)),
    ...entreeNotifs(dmKey(d.id)),
    { label: 'Voir la fiche', run: () => openProfile(d.other.id) },
    ...(isBot(d.other.id) ? [] : copy('Copier le pseudo', d.other.pseudo)),
  ]

  const enVocal = $derived(voice.state !== 'idle' && !!voiceChannel)
  const musiqueIci = $derived(enVocal && app.on('musique') && !!voice.channelId && !!app.music[voice.channelId]?.state?.meta)
  const modere = (p: { mic_off?: boolean; sound_off?: boolean }) => !!(p.mic_off || p.sound_off)

  const copy = (label: string, text: string) => [{ label, run: () => void navigator.clipboard.writeText(text).catch((e) => notify.error(e, 'Copie impossible')) }]
</script>

{#snippet title(label: string, kind: ChannelKind)}
  <div class="side-title side-title--add">
    <span class="row">{label}</span>
    {#if canCreate}<BoutonIcone icone="plus" label="Créer un salon {SECTION[kind]}" taille="sm" tailleIcone={14} class="side-add" onclick={() => openNewChannel(detail!.server.id, kind)} />{/if}
  </div>
{/snippet}

{#snippet plus(nom: string, items: () => MenuItem[])}
  <BoutonIcone icone="more" label="Actions de {nom}" taille="sm" tailleIcone={15} class="nav-plus" tabindex={-1} aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, items())} />
{/snippet}

{#snippet indic(k: string)}
  {@const n = app.mentionCount(k)}
  {#if niveauNotifs(k) === 'none'}<span class="muet" role="img" title="Notifications coupées" aria-label="Notifications coupées"><Icon name="clocheoff" size={13} /></span>{/if}
  {#if draftKeys.has(k)}<span class="draft" title="Brouillon" aria-label="Brouillon"><Icon name="edit" size={13} /></span>{/if}
  {#if n}<span class="pip" aria-label="{n} mentions">{n}</span>{:else if app.unread[k]}<span class="pip pip-nb" aria-label="{app.unread[k]} nouveaux messages">{badge(app.unread[k])}</span>{/if}
{/snippet}

<svelte:element this={integre ? 'div' : 'aside'} class="side" class:side--integre={!!integre}>
  {#if service}
    <ServiceNav {service} integre={!!integre} />
  {:else if space?.visible()}
    <space.nav />
  {:else if detail}
    {#if !integre}
      <div class="side-head">
        <ServerIcon server={detail.server} size="lg" />
        <h2><button class="side-name" title={detail.server.name} bind:this={srvBtn} onclick={() => menuFrom(srvBtn!, serverMenu())} aria-haspopup="menu"><span class="v-ell">{detail.server.name}</span><Icon name="bas" size={14} /></button></h2>
        <BoutonIcone icone="sliders" label="Paramètres du serveur" onclick={onserver} />
      </div>
    {/if}
    <div class="side-list" use:ctx={() => createItem('text')}>
      {@render title('Salons texte', 'text')}
      {#each text as c (c.id)}
        {@const k = channelKey(c.id)}
        <div class="nav-ligne">
          <a class="nav-item" use:ctx={() => channelMenu(c)} class:fresh={channelCreate.fresh === c.id} class:active={activeChannel === c.id} class:unread={app.unread[k]} href={hrefs.channel(detail.server.id, c.id)} aria-current={activeChannel === c.id ? 'page' : undefined}>
            <Icon name={c.locked ? 'lock' : 'hash'} size={16} /><span class="v-ell" title={c.name}>{c.name}</span>
            {@render indic(k)}
          </a>
          {@render plus(c.name, () => channelMenu(c))}
        </div>
      {/each}
      {#if vids.length}
        {@render title('Vidéos et musique', 'videos')}
        {#each vids as c (c.id)}
          {@const k = channelKey(c.id)}
          <div class="nav-ligne">
            <a class="nav-item" use:ctx={() => channelMenu(c)} class:fresh={channelCreate.fresh === c.id} class:active={activeChannel === c.id} class:unread={app.unread[k]} href={hrefs.channel(detail.server.id, c.id)} aria-current={activeChannel === c.id ? 'page' : undefined}>
              <Icon name={c.kind === 'music' ? 'headphones' : 'video'} size={16} /><span class="v-ell" title={c.name}>{c.name}</span>
              {@render indic(k)}
            </a>
            {@render plus(c.name, () => channelMenu(c))}
          </div>
          {#each upcoming.filter((u) => u.c.id === c.id) as { s } (s.id)}
            <a class="nav-item session-item" href={hrefs.channel(detail.server.id, c.id, 'sessions')} title="Séance « {s.title} »">
              <Icon name="horloge" size={14} /><span class="v-ell">{s.title}</span><span class="session-when">{when(s.starts_at)}</span>
            </a>
          {/each}
        {/each}
      {/if}
      {@render title('Salons vocaux', 'voice')}
      {#each vocal as c (c.id)}
        <div class="nav-ligne">
          <a class="nav-item" use:ctx={() => channelMenu(c)} class:fresh={channelCreate.fresh === c.id} class:active={activeChannel === c.id} class:occupe={app.voice[c.id]?.length} class:drop={!!dragged && dragged.from !== c.id} href={hrefs.channel(detail.server.id, c.id)} aria-current={activeChannel === c.id ? 'page' : undefined}
            ondragover={(e) => { if (dragged && dragged.from !== c.id) e.preventDefault() }}
            ondrop={(e) => { e.preventDefault(); if (dragged && dragged.from !== c.id) void api.voiceMove(dragged.from, dragged.user, c.id).catch(fail); dragged = null }}>
            <Icon name={c.kind === 'cinema' ? 'film' : 'volume'} size={16} /><span class="v-ell" title={c.name}>{c.name}</span>{#if app.cinema[c.id]}<span class="side-live" title="Film en cours : {app.cinema[c.id].state.meta?.title ?? ''}" role="img" aria-label="Film en cours"><Icon name="film" size={13} /></span>{/if}{#if app.watch[c.id]}<span class="side-live" title="Regarde une vidéo ensemble" role="img" aria-label="Regarde une vidéo ensemble"><Icon name="play" size={12} /></span>{/if}{#if app.music[c.id]}<span class="side-live" title="Écoute de la musique ensemble" role="img" aria-label="Écoute de la musique ensemble"><Icon name="note" size={13} /></span>{/if}
            {#if oldestSince(app.voice[c.id]) !== null}<VoiceTimer since={oldestSince(app.voice[c.id])!} />{/if}
          </a>
          {@render plus(c.name, () => channelMenu(c))}
        </div>
        {#if app.on('musique') && app.music[c.id] && !(musiqueIci && voice.channelId === c.id)}<div class="side-musique"><MusicMini channelId={c.id} /></div>{/if}
        {#if app.voice[c.id]?.length}
          <ul class="sub-list">
            {#each app.voice[c.id] as p (p.user_id)}
              {@const nom = app.nomDe(p.user_id, p.pseudo, detail.server.id)}
              <li class="vp" class:parle={!!voice.speaking[p.user_id]} use:apercuEcran={{ channelId: c.id, userId: p.user_id, pseudo: nom, actif: !!p.screen }} draggable={canDrag(c, p.user_id)} ondragstart={(e) => { if (!canDrag(c, p.user_id)) return e.preventDefault(); dragged = { from: c.id, user: p.user_id }; e.dataTransfer?.setData('text/plain', p.pseudo) }} ondragend={() => (dragged = null)} use:ctx={() => menuVocal(c, p)}><Avatar pseudo={p.pseudo} userId={p.user_id} serverId={detail.server.id} size="sm" speaking={!!voice.speaking[p.user_id]} /><span class="v-ell grow">{nom}</span>{#if voice.channelId === c.id}<Watchers list={voice.watchersOf(p.user_id)} />{/if}{#if p.screen}<button type="button" class="vp-ico vp-rose vp-ecran" aria-label="Regarder le partage d'écran de {nom}" title="Regarder le partage d'écran" disabled={!app.can(detail.server.id, 'connect', c.id)} onclick={() => ouvrirEcran(c, p.user_id)}><Icon name="monitor" size={14} /></button>{:else if p.camera}<span class="vp-ico vp-rose" role="img" aria-label="Caméra allumée" title="Caméra allumée"><Icon name="camera" size={14} /></span>{/if}{#if voice.channelId === c.id}{#if voice.states[p.user_id]?.deaf}<span class="vp-ico" role="img" aria-label="N'entend pas" title="N'entend pas"><Icon name="headphones-off" size={14} /></span>{:else if voice.states[p.user_id]?.muted}<span class="vp-ico" role="img" aria-label="Micro coupé" title="Micro coupé"><Icon name="mic-off" size={14} /></span>{/if}{/if}{#if modere(p)}<span class="vp-ico vp-mod" aria-hidden="true"><Icon name="bouclier" size={13} /></span>{/if}{#if p.sound_off}<span class="vp-ico vp-mod" role="img" aria-label="Son coupé par un modérateur" title="Son coupé par un modérateur"><Icon name="headphones-off" size={14} /></span>{/if}{#if p.mic_off}<span class="vp-ico vp-mod" role="img" aria-label="Micro coupé par un modérateur" title="Micro coupé par un modérateur"><Icon name="mic-off" size={14} /></span>{/if}{#if p.user_id !== app.meId}<BoutonIcone icone="more" label="Volume et actions pour {nom}" taille="sm" tailleIcone={15} class="v-survol vp-plus" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menuVocal(c, p))} />{/if}</li>
            {/each}
          </ul>
        {/if}
      {/each}
      {#if integre && app.can(detail.server.id, 'create_invites')}<button class="nav-item" onclick={() => (invitation.sid = detail.server.id)}><Icon name="plus" size={16} /><span class="v-ell">Inviter des gens</span></button>{/if}
      {#if integre}<button class="nav-item" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, choixNotifsServeur(detail.server.id, detail.server.name))}><Icon name="cloche" size={16} /><span class="v-ell">Notifications</span></button>{/if}
      {#if integre}<button class="nav-item" onclick={onserver}><Icon name="sliders" size={16} /><span class="v-ell">Paramètres du serveur</span></button>{/if}
    </div>
  {:else}
    {#if !integre}
      <div class="side-head">
        <h2>Messages privés</h2>
        <BoutonIcone icone="plus" label="Nouveau message privé" onclick={onnewdm} />
      </div>
    {/if}
    <div class="side-list">
      {#if integre}
        <button class="nav-item" onclick={onnewdm}><Icon name="plus" size={16} /><span class="v-ell">Nouveau message</span></button>
      {:else}
        <a class="nav-item" class:active={route.name === 'home'} href={hrefs.home()} aria-current={route.name === 'home' ? 'page' : undefined}><Icon name="maison" size={16} /><span class="v-ell">Accueil</span></a>
        <div class="side-title">Conversations</div>
      {/if}
      {#each app.dms as d (d.id)}
        {@const k = dmKey(d.id)}
        {@const pr = app.presenceOf(d.other.id)}
        {@const nom = app.nomDe(d.other.id, d.other.pseudo)}
        <div class="nav-ligne">
          <a class="nav-item dm-item" use:ctx={() => dmMenu(d)} class:active={route.name === 'dm' && route.id === d.id} class:unread={app.unread[k]} href={hrefs.dm(d.id)} aria-current={route.name === 'dm' && route.id === d.id ? 'page' : undefined}>
            <Avatar pseudo={d.other.pseudo} userId={d.other.id} size="sm" status={pr} />
            <span class="v-ell">{nom}</span>{#if isBot(d.other.id)}<RoleBadge kind="bot" />{/if}
            {@render indic(k)}
          </a>
          {@render plus(nom, () => dmMenu(d))}
        </div>
      {:else}
        <p class="side-vide">{#if app.phase === 'panne'}Tes conversations reviennent dès que la messagerie répond.{:else}Aucune conversation. {integre ? '« Nouveau message »' : 'Le bouton «\u00a0+\u00a0»'} sert à écrire à quelqu'un.{/if}</p>
      {/each}
    </div>
  {/if}

  {#if !integre}<Dock {serverId} {onsettings} />{/if}
</svelte:element>
