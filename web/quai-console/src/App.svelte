<script lang="ts">
  import { LIENS_QUAI, lienQuaiActif, QuaiEcrans } from '@plbls/quai-ui'
  import Chargement from './composants/Chargement.svelte'
  import Confirmation from './composants/Confirmation.svelte'
  import Connexion from './composants/Connexion.svelte'
  import Fermee from './composants/Fermee.svelte'
  import Icone from './composants/Icone.svelte'
  import { PERMISSIONS_CONSOLE } from './lib/hote'
  import { routeur } from './lib/routeur.svelte'
  import type { SessionConsole } from './lib/session.svelte'
  import { echeance, libelleRaison } from './lib/statut'

  let { session }: { session: SessionConsole } = $props()
  let menu = $state(false)
  const route = $derived(routeur.courante)
  const lienActif = $derived(LIENS_QUAI.find((l) => lienQuaiActif(l.id, route.section)))
  const titre = $derived(route.section === 'service' && route.id ? route.id : route.section === 'service-modifier' && route.id ? `Modifier ${route.id}` : route.section === 'service-nouveau' ? 'Nouveau service' : (lienActif?.label ?? 'Quai'))
  const jusqua = $derived(session.statut ? echeance(session.statut) : null)

  $effect(() => { document.title = session.etat === 'ouverte' ? `${titre} · Console Quai` : 'Console Quai' })
  $effect(() => { void route; menu = false })
</script>

{#if session.etat === 'demarrage'}
  <main class="qc-ecran"><Chargement /></main>
{:else if session.etat === 'fermee'}
  <Fermee {session} />
{:else if session.etat === 'connexion'}
  <Connexion {session} />
{:else}
  <div class="qc-app" class:qc-app--menu={menu}>
    <nav class="qc-menu" aria-label="Sections de Quai">
      <p class="qc-marque"><Icone name="boite" size={20} /> Console Quai</p>
      <ul>
        {#each LIENS_QUAI as l (l.label)}
          <li><a href={routeur.lien(l.id)} aria-current={lienQuaiActif(l.id, route.section) ? 'page' : undefined}><Icone name={l.icon} size={18} /><span class="truncate">{l.label}</span></a></li>
        {/each}
      </ul>
      <div class="qc-pied">
        {#if session.statut}
          <p class="v-note"><span class="v-tag" class:att={session.statut.reason === 'forced'} class:ok={session.statut.reason !== 'forced'}>Ouverte</span>{' '}{libelleRaison(session.statut)}{jusqua ? ` Ouverte ${jusqua}.` : ''}</p>
        {/if}
        <p class="v-note">{session.moi?.name ?? 'console locale'}{session.version ? ` · Quai ${session.version}` : ''}</p>
        <button class="plbls-button plbls-button--contour plbls-button--compact" onclick={() => session.oublier()}><Icone name="sortie" size={16} /> Oublier le jeton</button>
      </div>
    </nav>
    <button class="qc-voile" aria-label="Fermer le menu" tabindex="-1" onclick={() => (menu = false)}></button>
    <div class="qc-principal">
      <header class="qc-tete">
        <button class="plbls-button plbls-button--discret plbls-button--compact qc-burger" aria-label="Menu" aria-expanded={menu} onclick={() => (menu = !menu)}><Icone name="menu" /></button>
        <h1 class="v-titre truncate">{titre}</h1>
      </header>
      <QuaiEcrans section={route.section} id={route.id} permissions={PERMISSIONS_CONSOLE} />
    </div>
  </div>
{/if}
<Confirmation />
