<script lang="ts">
  import { Attente, ContextMenu, ConfirmModal } from '@plbls/ui-svelte'
  import { loadDrafts } from '../../apps/estompe/lib/drafts.svelte'
  import { app } from '../../apps/estompe/lib/store.svelte'
  import { prefs } from '../../socle/lib/prefs.svelte'
  import { appliquerDecor, evenements } from '../../apps/estompe/lib/evenement.svelte'
  import { nomDeRoute, router } from '../../socle/lib/route.svelte'
  import { lieuOuvert, sessionOuverte } from './lib/session'
  import { offre } from '../../socle/registre'
  import { platform } from '../../socle/lib/platform'
  import { titrePage } from './lib/servicesnav'
  import LoginView from './views/LoginView.svelte'
  import ActivateView from './views/ActivateView.svelte'
  import JoinView from './views/JoinView.svelte'
  import DeniedView from './views/DeniedView.svelte'
  import Shell from './views/Shell.svelte'
  import IaHorsSession from '../../apps/ia/IaHorsSession.svelte'
  import { ESPACE_IA } from '../../apps/ia/ia'
  import OfflineView from './views/OfflineView.svelte'
  import ForcedUpdate from './components/ForcedUpdate.svelte'
  import MediaPicker from '../../apps/estompe/components/MediaPicker.svelte'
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
    if (connecte && !dansIa) return offre('suivreUtilisation')?.suivreUtilisation(() => lieuOuvert(app.phase, nomDeRoute(router.page)))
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
    document.title = titrePage(router.page, n)
    // Badge de l'icône (PWA installée, app de bureau) ; absent de certains navigateurs.
    void (n ? navigator.setAppBadge?.(n) : navigator.clearAppBadge?.())?.catch(() => {})
    void platform.notifications.setBadge?.(n)
  })
</script>

{#if Barre}<Barre />{/if}

{#if app.phase === 'loading'}
  <div class="acces">
    <Attente titre="Plbls ne répond pas" texte="Ouverture de Plbls…" reessayer={() => app.boot()} />
  </div>
{:else if dansIa && !connecte}
  <IaHorsSession />
{:else if app.phase === 'login'}
  <LoginView />
{:else if invitation}
  {#key invitation}<JoinView code={invitation} />{/key}
{:else if app.phase === 'denied'}
  <DeniedView />
{:else if app.phase === 'activate'}
  <ActivateView />
{:else if app.phase === 'offline'}
  <OfflineView />
{:else}
  <Shell />
{/if}

<ForcedUpdate />
<MediaPicker />
<ContextMenu />
<ConfirmModal />
<TelechargementsEnCours />
