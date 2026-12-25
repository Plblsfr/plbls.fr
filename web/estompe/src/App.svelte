<script lang="ts">
  import { Loader, Icon, ContextMenu, ConfirmModal, Alerte, Bouton } from '@plbls/ui-svelte'
  import { loadDrafts } from './lib/drafts.svelte'
  import { app } from './lib/store.svelte'
  import { prefs } from './lib/prefs.svelte'
  import { appliquerDecor, evenements } from './lib/evenement.svelte'
  import { hrefs, router } from './lib/route.svelte'
  import { sectionOuverte, sessionOuverte, suivreUtilisation } from './lib/battement'
  import { platform } from './lib/platform'
  import { titrePage } from './lib/servicesnav'
  import LoginView from './views/LoginView.svelte'
  import ActivateView from './views/ActivateView.svelte'
  import JoinView from './views/JoinView.svelte'
  import DeniedView from './views/DeniedView.svelte'
  import AdminView from './views/AdminView.svelte'
  import Shell from './views/Shell.svelte'
  import SectionsShell from './views/SectionsShell.svelte'
  import IaHorsSession from './sections/ia/IaHorsSession.svelte'
  import { ESPACE_IA } from './sections/ia/ia'
  import OfflineView from './views/OfflineView.svelte'
  import ForcedUpdate from './components/ForcedUpdate.svelte'
  import MediaPicker from './components/MediaPicker.svelte'
  import TelechargementsEnCours from './components/TelechargementsEnCours.svelte'

  void app.boot()
  void evenements.charger()
  void loadDrafts()
  platform.notifications.listenActions?.((conv) => app.readConv(conv))

  const Barre = platform.chrome
  const connecte = $derived(sessionOuverte(app.phase))
  const invitation = $derived((app.phase === 'denied' || app.phase === 'activate' || app.phase === 'sections') && router.current.name === 'join' ? router.current.code : '')
  const dansIa = $derived(!!platform.ia && router.current.name === 'space' && router.current.space === ESPACE_IA)
  $effect(() => {
    if (connecte && !dansIa) return suivreUtilisation(() => sectionOuverte(app.phase, router.current.name))
  })
  $effect(() => {
    document.documentElement.dataset.density = prefs.density
  })
  $effect(() => appliquerDecor(evenements.decor))
  $effect(() => {
    const t = setInterval(() => evenements.actualiserJour(), 60_000)
    return () => clearInterval(t)
  })
  // Thème de plbls-ui : « auto » suit le système ; la couleur de la barre du navigateur suit le thème affiché.
  $effect(() => {
    const root = document.documentElement
    root.setAttribute('data-theme', prefs.theme)
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', getComputedStyle(root).getPropertyValue('--papier').trim())
  })
  $effect(() => {
    const n = app.totalNotifs
    document.title = titrePage(router.current, n)
    // Badge de l'icône (PWA installée, app de bureau) ; absent de certains navigateurs.
    void (n ? navigator.setAppBadge?.(n) : navigator.clearAppBadge?.())?.catch(() => {})
    void platform.notifications.setBadge?.(n)
  })
</script>

{#if Barre}<Barre />{/if}

{#if app.phase === 'loading'}
  <div class="acces">
    <div class="acces-attente">
      <Loader size="lg" text="Ouverture de Plbls…" />
    </div>
  </div>
{:else if dansIa && !connecte}
  <IaHorsSession />
{:else if app.phase === 'login'}
  <LoginView />
{:else if invitation}
  {#key invitation}<JoinView code={invitation} />{/key}
{:else if app.phase === 'denied'}
  <DeniedView />
{:else if app.phase === 'admin'}
  <AdminView />
{:else if app.phase === 'activate'}
  <ActivateView />
{:else if app.phase === 'sections'}
  <SectionsShell />
{:else if app.phase === 'offline'}
  <OfflineView />
{:else if app.phase === 'error'}
  <main class="acces">
    <div class="acces-carte">
      <span class="acces-pastille dgr" aria-hidden="true"><Icon name="alerte" size={22} /></span>
      <h1>Plbls ne répond pas.</h1>
      <Alerte ton="danger">{app.error || 'Le serveur est injoignable.'}</Alerte>
      <Bouton bloc onclick={() => app.boot()}><Icon name="actualise" size={18} />Réessayer</Bouton>
    </div>
  </main>
{:else}
  <Shell />
{/if}

<ForcedUpdate />
<MediaPicker />
<ContextMenu />
<ConfirmModal />
<TelechargementsEnCours />
