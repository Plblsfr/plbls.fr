<script lang="ts">
  import { Attente, Icon, menuFrom } from '@plbls/ui-svelte'
  import ServiceNav from '../../components/ServiceNav.svelte'
  import { logout } from '../../lib/auth'
  import { config } from '../../lib/config'
  import { poserEntete } from '../../lib/entete.svelte'
  import { prefs, type Theme } from '../../lib/prefs.svelte'
  import { tiroirOuvert } from '../../lib/retour'
  import { router } from '../../lib/route.svelte'
  import { tiroirTactile } from '../../lib/tiroirtactile'
  import type { MoiService, ServiceInscrit } from '../registre'
  import { installation } from './installation.svelte'

  let { service, moi }: { service: ServiceInscrit; moi: MoiService } = $props()
  let nav = $state(false)
  let compte = $state<HTMLElement>()
  const ici = $derived(router.current.name === 'service' ? router.current : { section: undefined, id: undefined })
  const liens = $derived(service.onglets(ici.section, ici.id))
  const titre = $derived(liens.find((l) => l.actif)?.label)
  const nom = $derived(moi.name || 'Mon compte')
  const THEMES: [Theme, string][] = [['auto', 'Thème de l’appareil'], ['light', 'Thème clair'], ['dark', 'Thème sombre']]

  poserEntete({ menu: () => (nav = true), titre: () => titre })
  $effect(() => { document.title = titre ? `${titre} · ${service.nom}` : service.nom })
  $effect(() => { void router.current; if (nav) return tiroirOuvert(() => (nav = false)) })

  let espace = $state.raw<Awaited<ReturnType<ServiceInscrit['espace']>>['default']>()
  let erreur = $state('')
  async function ouvrir() {
    try { espace = (await service.espace()).default; erreur = '' }
    catch { erreur = 'Vérifie ta connexion, puis réessaie.' }
  }
  void ouvrir()

  const ouvrirMenu = () => menuFrom(compte!, [
    ...THEMES.map(([valeur, label]) => ({ label, checked: prefs.theme === valeur, run: () => { prefs.theme = valeur; prefs.save() } })),
    ...(installation.possible ? [{ label: `Installer ${service.nom}`, icone: 'telecharge' as const, sep: true, run: () => void installation.proposer() }] : []),
    { label: 'Ouvrir Plbls', icone: 'plbls', sep: !installation.possible, run: () => router.historique.partir(() => { location.href = config.webUrl }) },
    { label: 'Se déconnecter', icone: 'sortie', run: () => void logout(location.origin + location.pathname) },
  ], true)
</script>

<div class="app solo" data-nav={nav ? 'open' : 'closed'} use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }}>
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as Element).closest('a')) nav = false }}>
    <aside class="side">
      <a class="marque" href={service.adresse}><Icon name={service.icone} size={36} />{service.nom}</a>
      <ServiceNav service={{ titre: service.nom, icon: service.icone, liens }} integre />
      <div class="me-bar">
        <button class="me-id" bind:this={compte} onclick={ouvrirMenu} aria-haspopup="menu">
          <span class="v-av c1" aria-hidden="true">{nom.slice(0, 1).toUpperCase()}</span>
          <span class="me-text"><strong>{nom}</strong><span>Compte et réglages</span></span>
        </button>
      </div>
    </aside>
  </div>
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>
  <main class="main" id="main" tabindex="-1">
    {#if espace}{@const Espace = espace}<Espace section={ici.section} id={ici.id} />
    {:else}<Attente titre="{service.nom} ne s’ouvre pas" texte="Ouverture de {service.nom}…" {erreur} reessayer={ouvrir} />{/if}
  </main>
</div>

<style>
  .marque { display: flex; align-items: center; gap: 10px; flex: none; min-height: 60px; padding: 0 18px; color: var(--encre); font: 700 20px var(--f-titre); letter-spacing: -0.03em; text-decoration: none; }
  .marque:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  .me-bar { flex: none; margin: 10px; }
  @media (min-width: 900.02px) { .solo { grid-template-columns: var(--side-l, 272px) minmax(0, 1fr); } }
</style>
