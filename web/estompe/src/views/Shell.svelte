<script lang="ts">
  import Particules from '../components/evenements/Particules.svelte'
  import { Attente, Icon, menuFrom, pluriel } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { badge } from '../lib/format'
  import { router, hrefs, type Route } from '../lib/route.svelte'
  import type { Service } from '../lib/services'
  import { channelKey, dmKey, isVoiceKind } from '../lib/types'
  import ServerRail from '../components/ServerRail.svelte'
  import SidePanel from '../components/SidePanel.svelte'
  import BarreAppel from '../components/BarreAppel.svelte'
  import Dock from '../components/Dock.svelte'
  import EspacesBarre from '../components/EspacesBarre.svelte'
  import { aTraiter } from '../lib/atraiter.svelte'
  import { prefs } from '../lib/prefs.svelte'
  import { animerRail } from '../lib/rail'
  import MusicDock from '../blocks/musique/MusicDock.svelte'
  import SoloDock from '../blocks/videos/SoloDock.svelte'
  import ChatView from '../components/ChatView.svelte'
  import { voice } from '../blocks/vocal/voice.svelte'
  import VoiceChannelView from '../blocks/vocal/VoiceChannelView.svelte'
  import ScreenMini from '../blocks/vocal/ScreenMini.svelte'
  import VideosView from '../blocks/videos/VideosView.svelte'
  import { videos } from '../blocks/videos/videos.svelte'
  import HomeView from './HomeView.svelte'
  import JoinView from './JoinView.svelte'
  import SansAcces from './SansAcces.svelte'
  import EspaceDiffere from '../components/EspaceDiffere.svelte'
  import Entete from '../components/Entete.svelte'
  import { ESPACES } from '../lib/espaces'
  import { voyages } from '../sections/escale/voyages.svelte'
  import CreateJoinModal from '../components/CreateJoinModal.svelte'
  import InviterModal from '../components/InviterModal.svelte'
  import { invitation } from '../lib/invitation.svelte'
  import NewDMModal from '../components/NewDMModal.svelte'
  import SettingsModal from '../components/SettingsModal.svelte'
  import Bienvenue from '../components/nouveautes/Bienvenue.svelte'
  import { nouveautes } from '../lib/nouveautes.svelte'
  import { saveLastView } from '../lib/lastview'
  import { openSettings } from '../lib/settings.svelte'
  import ProfileModal from '../components/ProfileModal.svelte'
  import { profileNav } from '../lib/profile.svelte'
  import { channelMod, moderation } from '../lib/moderation.svelte'
  import ModerationModal from '../components/ModerationModal.svelte'
  import ChannelModModal from '../components/ChannelModModal.svelte'
  import CreateChannelModal from '../components/CreateChannelModal.svelte'
  import { channelCreate } from '../lib/channel-create.svelte'
  import ServerSettingsModal from '../components/ServerSettingsModal.svelte'
  import ReportModal from '../blocks/signalements/ReportModal.svelte'
  import { openReport, reportNav } from '../blocks/signalements/report.svelte'
  import { platform } from '../lib/platform'
  import { searchNav, openSearch } from '../lib/search.svelte'
  import SearchModal from '../components/SearchModal.svelte'
  import PhotosRecues from '../components/PhotosRecues.svelte'
  import Marge from '../components/Marge.svelte'
  import { marge, ongletEffectif } from '../lib/marge.svelte'
  import { menuMoi } from '../components/SidePanel.svelte'
  import { poserEntete } from '../lib/entete.svelte'
  import { tiroirParRetour, tiroirOuvert } from '../lib/retour'
  import { tiroirTactile } from '../lib/tiroirtactile'

  const AILLEURS = 'Tes autres services marchent : ils sont dans le menu. Tes messages reviennent ici dès que ça répond.'

  let nav = $state(false)
  poserEntete({ menu: () => (nav = true), chercher: openSearch })
  let modal = $state<'' | 'create' | 'dm'>('')
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))

  $effect(() => { void router.current; if (nav) return tiroirOuvert(() => (nav = false)) })

  $effect(() => {
    if (!channelCreate.done) return
    const t = setTimeout(() => (channelCreate.done = null), 8000)
    return () => clearTimeout(t)
  })

  const route = $derived(router.page)
  const reglages = $derived(router.current.name === 'parametres')
  const reglagesServeur = $derived(route.name === 'channel' ? route.reglages : undefined)
  const messagerieEnPanne = $derived(app.phase === 'panne')
  const serverId = $derived(route.name === 'channel' ? route.serverId : '')
  const detail = $derived(serverId ? app.details[serverId] : undefined)

  // Salon à afficher : celui de l'URL, sinon le premier salon texte du serveur.
  const channel = $derived.by(() => {
    if (route.name !== 'channel' || route.reglages !== undefined || !detail) return undefined
    const list = detail.channels
    return list.find((c) => c.id === route.channelId) ?? list.find((c) => c.kind === 'text') ?? list[0]
  })

  const convKey = $derived.by(() => {
    if (route.name === 'dm') return dmKey(route.id)
    if (channel?.kind === 'text') return channelKey(channel.id)
    return null
  })

  const convMarge = $derived(convKey ?? (channel && !isVoiceKind(channel.kind) ? channelKey(channel.id) : null))

  $effect(() => {
    searchNav.convKey = convKey ?? ''
    searchNav.serverId = serverId
  })

  const discussion = $derived(channel && !isVoiceKind(channel.kind) && route.name === 'channel' && videos.onglet(channel.id, { messageId: route.messageId, onglet: router.parametre('onglet') }) === 'chat')
  const convOuverte = $derived(convKey ?? (channel && discussion ? channelKey(channel.id) : null))

  $effect(() => {
    const key = convOuverte
    nav = false
    marge.fermerSuperposee()
    if (!messagerieEnPanne) void app.open(key)
  })

  $effect(() => marge.demarrer())
  let versAdmin = false
  $effect(() => { void router.current; nav = versAdmin; versAdmin = false })
  const suivreLien = (cible: HTMLElement) => {
    const lien = cible.closest('a')
    if (!lien) return
    versAdmin = etroit && router.current.name !== 'admin' && !!lien.getAttribute('href')?.startsWith('#/admin')
    nav = versAdmin
  }
  const page = $derived(reglages || (reglagesServeur !== undefined && !!detail))
  let etroit = $state(false)
  let serre = $state(false)
  const suivreLargeur = (max: number, regler: (v: boolean) => void) => {
    if (typeof matchMedia !== 'function') return
    const mq = matchMedia(`(max-width: ${max}px)`)
    const suivre = () => regler(mq.matches)
    suivre()
    mq.addEventListener('change', suivre)
    return () => mq.removeEventListener('change', suivre)
  }
  $effect(() => suivreLargeur(900, (v) => (etroit = v)))
  $effect(() => suivreLargeur(1200, (v) => (serre = v)))
  const discussions = $derived(app.phase !== 'sections')
  const mode = $derived(etroit ? 'tiroir' : discussions ? prefs.navigation : 'classique')
  const replie = $derived(!etroit && prefs.menuReplie)
  const sansPanneau = $derived(etroit || mode === 'arbre' || (serre && page) || (!discussions && route.name === 'home'))
  const reduit = () => prefs.reduceMotion || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches)
  const basculer = () => void animerRail(document, reduit(), async () => { prefs.menuReplie = !prefs.menuReplie; prefs.save(); await tick() })
  const onglet = $derived(ongletEffectif(marge.onglet, !!detail && route.name === 'channel', !!convMarge))
  const avecMarge = $derived(marge.visible && !!onglet && !page)
  $effect(() => { if (avecMarge && !marge.large) nav = false })
  const onglets = $derived(page || (!convKey && !channel))
  const ouvrirReglages = () => { nav = false; openSettings() }
  const ouvrirReglagesServeur = (id = serverId) => { nav = false; router.go(hrefs.reglagesServeur(id)) }
  const tenirSaisie = (e: FocusEvent) => {
    const champ = e.target as HTMLElement
    champ.toggleAttribute('data-quitte', true)
    setTimeout(() => champ.removeAttribute('data-quitte'), 300)
  }
  let moiBtn = $state<HTMLElement>()
  const ouvrirMoi = () => menuFrom(moiBtn!, menuMoi(serverId), true)

  $effect(() => saveLastView(app.meId, router.adresse))

  $effect(() => { const moi = app.meId || app.compte.sub; if (moi) void voyages.demarrer(moi) })
  $effect(() => aTraiter.suivre())
  $effect(() => { if (app.meId && app.servers.length && app.servers.every((s) => app.details[s.id])) untrack(() => voice.rappeler((id) => app.channel(id)?.channel.name)) })
  const demarrage = $derived((Object.keys(app.attentes) as Service[]).some((s) => !app.pannes[s]))
  $effect(() => {
    if (demarrage) return
    if (route.name === 'home' || route.name === 'admin') untrack(() => void aTraiter.relire())
  })
  const SERVICES: Partial<Record<Route['name'], Service>> = { films: 'movies', regie: 'regie', stats: 'stats', tirelire: 'tirelire', griffon: 'griffon', pellicule: 'pellicule', voyages: 'escale' }
  const service = $derived(SERVICES[route.name])
  const ouvert = $derived(!!service && (app[service] || !!app.attentes[service]))
  const space = $derived(route.name === 'space' ? platform.spaces.find((s) => s.id === route.space) : undefined)
  const introuvable = $derived(route.name === 'channel' && !!route.serverId && (app.details[route.serverId] ? !!route.channelId && !detail?.channels.some((c) => c.id === route.channelId) : !app.servers.some((s) => s.id === route.serverId)))
  const dmPerdu = $derived(route.name === 'dm' && !app.dms.some((d) => d.id === route.id))
</script>

<svelte:window onkeydown={(e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); openSearch() }
  if (platform.reportShortcut && e.ctrlKey && e.altKey && e.code === 'KeyB') { e.preventDefault(); void openReport() }
  if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key === '.') { e.preventDefault(); marge.basculer() }
  if (e.key === 'Escape' && nav && !e.defaultPrevented) nav = false
}} />
<a class="skip-link" href="#main" onclick={(e) => { e.preventDefault(); document.getElementById("main")?.focus() }}>Aller au contenu</a>
{#snippet dock()}<Dock {serverId} onsettings={ouvrirReglages} compact={replie} sansCompte={etroit} />{/snippet}
{#snippet panneau(id: string, integre?: 'service' | 'discussions')}
  <SidePanel
    serverId={id}
    {integre}
    activeChannel={channel?.id}
    onnewdm={() => (modal = 'dm')}
    onsettings={ouvrirReglages}
    onserver={() => ouvrirReglagesServeur(id)}
  />
{/snippet}
{#snippet deplie(id: string | undefined)}{@render panneau(id ?? '', id === undefined ? 'service' : 'discussions')}{/snippet}
<div class="app" use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }} data-nav={nav ? 'open' : 'closed'} data-marge={avecMarge ? 'ouverte' : 'fermee'} data-onglets={onglets ? '' : undefined} data-sans-panneau={sansPanneau ? '' : undefined} data-espaces={mode === 'espaces' ? '' : undefined} style:--marge-l="{marge.largeur}px">
  {#if mode === 'espaces'}<EspacesBarre />{/if}
  <div class="nav-drawer" role="presentation" onclick={(e) => suivreLien(e.target as HTMLElement)}>
    <ServerRail onadd={() => (modal = 'create')} onserver={ouvrirReglagesServeur} {replie} onbascule={basculer} {mode} dock={sansPanneau ? dock : undefined} {deplie} />
    {#if !sansPanneau}{@render panneau(serverId)}{/if}
  </div>
  {#if app.on('musique')}<MusicDock />{/if}
  <SoloDock />
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>

  <main class="main" id="main" tabindex="-1" onfocusout={tenirSaisie}>
    <Particules />
    {#if etroit}<BarreAppel onouvrir={() => (nav = true)} />{/if}
    {#if app.coupure}
      <div class="conn-banner" role="status">Reconnexion en cours…</div>
    {:else if voice.reconnexion}
      <div class="conn-banner" role="status">Vocal : reconnexion en cours…</div>
    {:else if voice.perdu}
      <div class="conn-banner conn-vocal" role="alert">
        <span>{voice.perdu.motif}{voice.retourAuto ? ' On réessaie tout seul dans quelques secondes.' : ''}</span>
        <button class="v-btn sm" disabled={voice.state !== 'idle'} onclick={() => void voice.revenir()}>Rejoindre</button>
        <button class="v-btn sm" onclick={() => void voice.leave()}>{voice.perdu.rappel ? 'Non merci' : 'Quitter'}</button>
      </div>
    {/if}
    {#if reglages}
      <SettingsModal section={router.current.name === 'parametres' ? router.current.section : undefined} onclose={() => router.quitterAnnexe(hrefs.home())} />
    {:else if reglagesServeur !== undefined && detail}
      {#key serverId}<ServerSettingsModal {detail} section={reglagesServeur} onclose={() => router.quitterAnnexe(hrefs.channel(serverId))} />{/key}
    {:else if route.name === 'admin' && app.adminSections.length}
      <EspaceDiffere charger={ESPACES.admin} section={route.section} />
    {:else if ouvert && route.name === 'films'}
      <EspaceDiffere charger={ESPACES.films} service="movies" section={route.section} id={route.id} />
    {:else if ouvert && route.name === 'regie'}
      <EspaceDiffere charger={ESPACES.regie} service="regie" section={route.section} />
    {:else if ouvert && route.name === 'stats'}
      <EspaceDiffere charger={ESPACES.sablier} service="stats" section={route.section} id={route.id} detail={route.detail} />
    {:else if ouvert && route.name === 'tirelire'}
      <EspaceDiffere charger={ESPACES.tirelire} service="tirelire" section={route.section} id={route.id} requete={route.requete} />
    {:else if ouvert && route.name === 'griffon'}
      <EspaceDiffere charger={ESPACES.griffon} service="griffon" section={route.section} id={route.id} requete={route.requete} />
    {:else if ouvert && route.name === 'pellicule'}
      <EspaceDiffere charger={ESPACES.pellicule} service="pellicule" section={route.section} id={route.id} />
    {:else if ouvert && route.name === 'voyages'}
      <EspaceDiffere charger={ESPACES.voyages} service="escale" section={route.section} id={route.id} detail={route.detail} requete={route.requete} />
    {:else if route.name === 'atelier' && discussions}
      <EspaceDiffere charger={ESPACES.atelier} />
    {:else if route.name === 'space' && space?.visible()}
      <space.page section={route.section} />
    {:else if messagerieEnPanne}
      <Entete titre="Messages" />
      <Attente titre="La messagerie ne répond pas" erreur={AILLEURS} reessayer={() => app.redemander()} />
    {:else if route.name === 'join'}
      {#key route.code}<JoinView code={route.code} />{/key}
    {:else if introuvable || dmPerdu}
      <SansAcces nom={route.name} />
    {:else if convKey}
      {#key convKey}
        <ChatView
          {convKey}
          title={route.name === 'dm' ? (app.nomDm(route.id) ?? '…') : (channel?.name ?? '')}
          sujet={route.name === 'dm' ? '' : [channel?.topic, channel?.slowmode ? `mode lent ${channel.slowmode} s` : ''].filter(Boolean).join(' · ')}
          onmenu={() => (nav = true)}
        />
      {/key}
    {:else if channel && isVoiceKind(channel.kind)}
      <VoiceChannelView {channel} onmenu={() => (nav = true)} />
    {:else if channel?.kind === 'videos' || channel?.kind === 'music'}
      {#key channel.id}<VideosView {channel} {serverId} onmenu={() => (nav = true)} />{/key}
    {:else if route.name === 'admin' && ((app.attentes.vigie && !app.pannes.vigie) || (app.attentes.grenier && !app.pannes.grenier) || (app.attentes.sentinelle && !app.pannes.sentinelle))}
      <Entete titre="Administration" />
      <Attente titre="Plbls ne répond pas" texte="Ouverture de la page…" reessayer={() => app.redemander()} />
    {:else if service || route.name === 'admin' || route.name === 'space'}
      <SansAcces nom={route.name} />
    {:else}
      <HomeView oncreate={() => { nav = false; modal = 'create' }} onecrire={() => (modal = 'dm')} />
    {/if}
    <ScreenMini />
  </main>
  {#if avecMarge && onglet}<Marge detail={route.name === 'channel' ? detail : undefined} convKey={convMarge} {onglet} />{/if}

  <nav class="tabbar" aria-label="Onglets">
    <a class="tab" href={hrefs.home()} aria-label={app.totalNotifs ? `Accueil, ${pluriel(app.totalNotifs, 'message')} non lu${app.totalNotifs > 1 ? 's' : ''}` : undefined} aria-current={route.name === 'home' && !reglages && !nav ? 'page' : undefined} onclick={() => (nav = false)}><Icon name="maison" size={22} /><span>Accueil</span>{#if app.totalNotifs}<span class="pip" aria-hidden="true">{badge(app.totalNotifs)}</span>{/if}</a>
    <button class="tab" aria-expanded={nav} onclick={() => (nav = !nav)}><Icon name="menu" size={22} /><span>Menu</span></button>
    <button class="tab" onclick={() => { nav = false; openSearch() }}><Icon name="cherche" size={22} /><span>Recherche</span></button>
    <button class="tab" bind:this={moiBtn} aria-haspopup="menu" onclick={ouvrirMoi}><Icon name="perso" size={22} /><span>Moi</span></button>
  </nav>
</div>

{#if searchNav.open}<SearchModal onclose={() => (searchNav.open = false)} />{/if}
<PhotosRecues />
{#if modal === 'create'}<CreateJoinModal onclose={() => (modal = '')} />{/if}
{#if modal === 'dm'}<NewDMModal onclose={() => (modal = '')} />{/if}
{#if invitation.sid}<InviterModal sid={invitation.sid} onclose={() => (invitation.sid = '')} />{/if}
{#if reportNav.open}<ReportModal onclose={() => (reportNav.open = false)} />{/if}
{#if profileNav.open}<ProfileModal {...profileNav.open} onclose={() => (profileNav.open = null)} />{/if}
{#if channelCreate.at}<CreateChannelModal {...channelCreate.at} onclose={() => (channelCreate.at = null)} />{/if}
{#if channelCreate.done}
  <div class="cc-done" role="status">
    <span class="v-ell">Salon « {channelCreate.done.channel.name} » créé</span>
    <button class="v-btn sm sec" onclick={() => { channelCreate.done = null; ouvrirReglagesServeur() }}>Réglages</button>
  </div>
{/if}
{#if channelMod.at}<ChannelModModal {...channelMod.at} onclose={() => (channelMod.at = null)} />{/if}
{#if moderation.at}<ModerationModal {...moderation.at} onclose={() => (moderation.at = null)} />{/if}
{#if nouveautes.bienvenue}{@const n = nouveautes.bienvenue}<Bienvenue note={n} onfermer={() => nouveautes.accueillir(n.id)} onnote={() => { nouveautes.accueillir(n.id); openSettings('nouveautes') }} />{/if}

