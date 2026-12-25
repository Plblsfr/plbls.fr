<script lang="ts">
  import Particules from '../components/evenements/Particules.svelte'
  import { Icon, Loader, menuFrom } from '@plbls/ui-svelte'
  import { tick, untrack } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { notify } from '../lib/ui'
  import { router, hrefs } from '../lib/route.svelte'
  import { channelKey, dmKey, isVoiceKind } from '../lib/types'
  import ServerRail from '../components/ServerRail.svelte'
  import SidePanel from '../components/SidePanel.svelte'
  import Dock from '../components/Dock.svelte'
  import ServiceBande from '../components/ServiceBande.svelte'
  import EspacesBarre from '../components/EspacesBarre.svelte'
  import { prefs } from '../lib/prefs.svelte'
  import { animerRail, basculerRail, railReplie } from '../lib/rail'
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
  import EspaceDiffere from '../components/EspaceDiffere.svelte'
  import { ESPACES } from '../lib/espaces'
  import { voyages, voyagesActifs } from '../sections/escale/voyages.svelte'
  import CreateJoinModal from '../components/CreateJoinModal.svelte'
  import NewDMModal from '../components/NewDMModal.svelte'
  import SettingsModal from '../components/SettingsModal.svelte'
  import Bienvenue from '../components/nouveautes/Bienvenue.svelte'
  import { nouveautes } from '../lib/nouveautes.svelte'
  import { saveLastView } from '../lib/lastview'
  import { openSettings, settingsNav } from '../lib/settings.svelte'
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
  import { tiroirParRetour } from '../lib/retour'
  import { tiroirTactile } from '../lib/tiroirtactile'

  let nav = $state(false)
  let modal = $state<'' | 'create' | 'dm' | 'settings' | 'server'>('')
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))

  $effect(() => { if (settingsNav.request) ouvrir('settings') })
  $effect(() => {
    if (!channelCreate.done) return
    const t = setTimeout(() => (channelCreate.done = null), 8000)
    return () => clearTimeout(t)
  })

  const route = $derived(router.current)
  const serverId = $derived(route.name === 'channel' ? route.serverId : '')
  const detail = $derived(serverId ? app.details[serverId] : undefined)

  // Salon à afficher : celui de l'URL, sinon le premier salon texte du serveur.
  const channel = $derived.by(() => {
    if (route.name !== 'channel' || !detail) return undefined
    const list = detail.channels
    return list.find((c) => c.id === route.channelId) ?? list.find((c) => c.kind === 'text') ?? list[0]
  })

  const convKey = $derived.by(() => {
    if (route.name === 'dm') return dmKey(route.id)
    if (channel?.kind === 'text') return channelKey(channel.id)
    return null
  })

  $effect(() => {
    searchNav.convKey = convKey ?? ''
    searchNav.serverId = serverId
  })

  const discussion = $derived(channel && !isVoiceKind(channel.kind) && route.name === 'channel' && videos.onglet(channel.id, route) === 'chat')
  const convOuverte = $derived(convKey ?? (channel && discussion ? channelKey(channel.id) : null))

  $effect(() => {
    const key = convOuverte
    nav = false
    marge.fermerSuperposee()
    void app.open(key).catch(() => {})
  })

  $effect(() => marge.demarrer())
  let routeVue = router.current
  $effect(() => {
    const r = route
    if (r === routeVue) return
    routeVue = r
    untrack(() => { nav = false; if (modal === 'settings' || modal === 'server') modal = '' })
  })
  const page = $derived(modal === 'settings' || (modal === 'server' && !!detail))
  let etroit = $state(false)
  $effect(() => {
    if (typeof matchMedia !== 'function') return
    const mq = matchMedia('(max-width: 900px)')
    const suivre = () => (etroit = mq.matches)
    suivre()
    mq.addEventListener('change', suivre)
    return () => mq.removeEventListener('change', suivre)
  })
  const replie = $derived(railReplie(prefs.railReplie, 'messagerie', etroit, prefs.navigation))
  const arbre = $derived(prefs.navigation === 'arbre' && !replie)
  const reduit = () => prefs.reduceMotion || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches)
  const basculer = () => void animerRail(document, reduit(), async () => { prefs.railReplie = basculerRail(prefs.railReplie, 'messagerie'); prefs.save(); await tick() })
  const onglet = $derived(ongletEffectif(marge.onglet, !!detail && route.name === 'channel', !!convKey))
  const avecMarge = $derived(marge.visible && !!onglet && !page)
  $effect(() => { if (avecMarge && !marge.large) nav = false })
  const onglets = $derived(route.name === 'home' || nav)
  const ouvrir = (m: typeof modal) => { nav = false; modal = m }
  async function ouvrirServeur(id: string) {
    if (serverId !== id) {
      const arrivee = new Promise((r) => window.addEventListener('hashchange', r, { once: true }))
      router.go(hrefs.channel(id))
      await arrivee
      await tick()
    }
    ouvrir('server')
  }
  let moiBtn = $state<HTMLElement>()
  const ouvrirMoi = () => menuFrom(moiBtn!, menuMoi(serverId, [{ label: 'Paramètres', sep: true, run: () => ouvrir('settings') }]), true)

  $effect(() => {
    if (route.name === 'channel' || route.name === 'dm') saveLastView(app.meId, location.hash)
  })

  // Espace réservé aux admins : retour à l'accueil sinon (le serveur refuse de toute façon).
  $effect(() => { if (route.name === 'admin' && !app.servicesEnCours && !app.adminSections.length) router.go('#/') })
  $effect(() => { if (route.name === 'films' && !app.servicesEnCours && !app.movies) router.go('#/') })
  $effect(() => { if (route.name === 'regie' && !app.servicesEnCours && !app.regie) router.go('#/') })
  $effect(() => { if (route.name === 'stats' && !app.servicesEnCours && !app.stats) router.go('#/') })
  $effect(() => { if (route.name === 'tirelire' && !app.servicesEnCours && !app.tirelire) router.go('#/') })
  $effect(() => { if (route.name === 'griffon' && !app.servicesEnCours && !app.griffon) router.go('#/') })
  $effect(() => { if (route.name === 'pellicule' && !app.servicesEnCours && !app.pellicule) router.go('#/') })
  $effect(() => { if (route.name === 'voyages' && !app.servicesEnCours && !voyagesActifs()) router.go('#/') })
  $effect(() => { if (app.meId) void voyages.demarrer(app.meId) })
  const SERVICES = ['films', 'regie', 'stats', 'tirelire', 'griffon', 'pellicule', 'voyages', 'admin']
  const space = $derived(route.name === 'space' ? platform.spaces.find((s) => s.id === route.space) : undefined)
  $effect(() => { if (route.name === 'space' && !space?.visible()) router.go('#/') })

  // Serveur inconnu (supprimé, quitté) : retour à l'accueil.
  $effect(() => {
    if (route.name === 'channel' && !app.details[route.serverId] && app.phase === 'ready') {
      const known = app.servers.some((s) => s.id === route.serverId)
      if (!known) { router.go('#/'); notify.info("Ce serveur n'existe plus ou n'est plus accessible.") }
    }
  })
</script>

<svelte:window onkeydown={(e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); openSearch() }
  if (platform.reportShortcut && e.ctrlKey && e.altKey && e.code === 'KeyB') { e.preventDefault(); void openReport() }
  if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key === '.') { e.preventDefault(); marge.basculer() }
  if (e.key === 'Escape' && nav && !e.defaultPrevented) nav = false
}} />
<a class="skip-link" href="#main" onclick={(e) => { e.preventDefault(); document.getElementById("main")?.focus() }}>Aller au contenu</a>
{#snippet dock()}<Dock {serverId} onsettings={() => ouvrir('settings')} compact={replie} />{/snippet}
{#snippet panneau(integre: boolean)}
  <SidePanel
    {serverId}
    {integre}
    activeChannel={channel?.id}
    onnewdm={() => (modal = 'dm')}
    onsettings={() => ouvrir('settings')}
    onserver={() => ouvrir('server')}
  />
{/snippet}
{#snippet panneauIntegre()}{@render panneau(true)}{/snippet}
<div class="app" use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }} data-nav={nav ? 'open' : 'closed'} data-marge={avecMarge ? 'ouverte' : 'fermee'} data-onglets={onglets ? '' : undefined} data-arbre={arbre ? '' : undefined} data-espaces={prefs.navigation === 'espaces' ? '' : undefined} style:--marge-l="{marge.largeur}px">
  {#if prefs.navigation === 'espaces'}<EspacesBarre />{/if}
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as HTMLElement).closest('a')) nav = false }}>
    <ServerRail onadd={() => (modal = 'create')} onserver={(id) => void ouvrirServeur(id)} {replie} onbascule={basculer} mode={prefs.navigation} dock={arbre ? dock : undefined} deplie={arbre ? panneauIntegre : undefined} />
    {#if !arbre}{@render panneau(false)}{/if}
  </div>
  {#if app.on('musique')}<MusicDock />{/if}
  <SoloDock />
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>

  <main class="main" id="main" tabindex="-1">
    <Particules />
    {#if app.coupure}
      <div class="conn-banner" role="status">Reconnexion en cours…</div>
    {:else if voice.reconnexion}
      <div class="conn-banner" role="status">Vocal : reconnexion en cours…</div>
    {:else if voice.perdu}
      <div class="conn-banner conn-vocal" role="alert">
        <span>{voice.perdu.motif}{voice.retourAuto ? ' Retour automatique en cours…' : ''}</span>
        <button class="v-btn sm" disabled={voice.state !== 'idle'} onclick={() => void voice.revenir()}>Rejoindre</button>
        <button class="v-btn sm" onclick={() => (voice.state === 'idle' ? voice.oublierPerdu() : void voice.leave())}>Quitter</button>
      </div>
    {/if}
    {#if !page}<ServiceBande onmenu={() => (nav = true)} />{/if}
    {#if modal === 'settings'}
      <SettingsModal onclose={() => (modal = '')} />
    {:else if modal === 'server' && detail}
      <ServerSettingsModal {detail} onclose={() => (modal = '')} />
    {:else if route.name === 'admin' && app.adminSections.length}
      <EspaceDiffere charger={ESPACES.admin} section={route.section} onmenu={() => (nav = true)} />
    {:else if route.name === 'films' && app.movies}
      <EspaceDiffere charger={ESPACES.films} section={route.section} id={route.id} onmenu={() => (nav = true)} />
    {:else if route.name === 'regie' && app.regie}
      <EspaceDiffere charger={ESPACES.regie} section={route.section} onmenu={() => (nav = true)} />
    {:else if route.name === 'stats' && app.stats}
      <EspaceDiffere charger={ESPACES.sablier} section={route.section} id={route.id} detail={route.detail} onmenu={() => (nav = true)} />
    {:else if route.name === 'tirelire' && app.tirelire}
      <EspaceDiffere charger={ESPACES.tirelire} section={route.section} id={route.id} requete={route.requete} onmenu={() => (nav = true)} />
    {:else if route.name === 'griffon' && app.griffon}
      <EspaceDiffere charger={ESPACES.griffon} section={route.section} id={route.id} requete={route.requete} onmenu={() => (nav = true)} />
    {:else if route.name === 'pellicule' && app.pellicule}
      <EspaceDiffere charger={ESPACES.pellicule} section={route.section} id={route.id} onmenu={() => (nav = true)} />
    {:else if route.name === 'voyages' && voyagesActifs()}
      <EspaceDiffere charger={ESPACES.voyages} section={route.section} id={route.id} detail={route.detail} requete={route.requete} onmenu={() => (nav = true)} />
    {:else if route.name === 'space' && space?.visible()}
      <space.page section={route.section} onmenu={() => (nav = true)} />
    {:else if route.name === 'join'}
      <JoinView code={route.code} />
    {:else if convKey}
      {#key convKey}
        <ChatView
          {convKey}
          title={route.name === 'dm' ? (app.dms.find((d) => d.id === route.id)?.other.pseudo ?? '…') : (channel?.name ?? '')}
          isDM={route.name === 'dm'}
          sujet={route.name === 'dm' ? '' : [channel?.topic, channel?.slowmode ? `mode lent ${channel.slowmode} s` : ''].filter(Boolean).join(' · ')}
          margeDispo={!!detail}
          onmenu={() => (nav = true)}
        />
      {/key}
    {:else if channel && isVoiceKind(channel.kind)}
      <VoiceChannelView {channel} onmenu={() => (nav = true)} />
    {:else if channel?.kind === 'videos' || channel?.kind === 'music'}
      {#key channel.id}<VideosView {channel} {serverId} onmenu={() => (nav = true)} />{/key}
    {:else if app.servicesEnCours && SERVICES.includes(route.name)}
      <div class="acces-attente"><Loader size="lg" text="Ouverture du service…" /></div>
    {:else}
      <HomeView onmenu={() => (nav = true)} oncreate={() => ouvrir('create')} />
    {/if}
    <ScreenMini />
  </main>
  {#if avecMarge && onglet}<Marge detail={route.name === 'channel' ? detail : undefined} {convKey} {onglet} />{/if}

  <nav class="tabbar" aria-label="Onglets">
    <a class="tab" href={hrefs.home()} aria-current={route.name === 'home' && !nav ? 'page' : undefined} onclick={() => (nav = false)}><Icon name="maison" size={22} /><span>Accueil</span></a>
    <button class="tab" aria-expanded={nav} onclick={() => (nav = !nav)}><Icon name="calque" size={22} /><span>Serveurs</span></button>
    <button class="tab" onclick={() => { nav = false; openSearch() }}><Icon name="cherche" size={22} /><span>Recherche</span></button>
    <button class="tab" bind:this={moiBtn} aria-haspopup="menu" onclick={ouvrirMoi}><Icon name="perso" size={22} /><span>Moi</span></button>
  </nav>
</div>

{#if searchNav.open}<SearchModal onclose={() => (searchNav.open = false)} />{/if}
<PhotosRecues />
{#if modal === 'create'}<CreateJoinModal onclose={() => (modal = '')} />{/if}
{#if modal === 'dm'}<NewDMModal onclose={() => (modal = '')} />{/if}
{#if reportNav.open}<ReportModal onclose={() => (reportNav.open = false)} />{/if}
{#if profileNav.open}<ProfileModal {...profileNav.open} onclose={() => (profileNav.open = null)} />{/if}
{#if channelCreate.at}<CreateChannelModal {...channelCreate.at} onclose={() => (channelCreate.at = null)} />{/if}
{#if channelCreate.done}
  <div class="cc-done" role="status">
    <span class="v-ell">Salon « {channelCreate.done.channel.name} » créé</span>
    <button class="v-btn sm sec" onclick={() => { channelCreate.done = null; ouvrir('server') }}>Réglages</button>
  </div>
{/if}
{#if channelMod.at}<ChannelModModal {...channelMod.at} onclose={() => (channelMod.at = null)} />{/if}
{#if moderation.at}<ModerationModal {...moderation.at} onclose={() => (moderation.at = null)} />{/if}
{#if nouveautes.bienvenue}{@const n = nouveautes.bienvenue}<Bienvenue note={n} onfermer={() => nouveautes.accueillir(n.id)} onnote={() => { nouveautes.accueillir(n.id); openSettings('nouveautes') }} />{/if}

