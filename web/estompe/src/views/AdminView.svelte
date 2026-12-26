<script lang="ts">
  import Particules from '../components/evenements/Particules.svelte'
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import AdminSpace from '../components/AdminSpace.svelte'
  import { adminSection, titreSection } from '../lib/admin'
  import { aTraiter } from '../lib/atraiter.svelte'
  import { logout } from '../lib/auth'
  import { poserEntete } from '../lib/entete.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import { tiroirOuvert, tiroirParRetour } from '../lib/retour'
  import { tiroirTactile } from '../lib/tiroirtactile'

  let nav = $state(false)
  poserEntete({ menu: () => (nav = true) })
  $effect(() => tiroirParRetour({ ouvert: () => nav, ouvrir: () => (nav = true) }))
  $effect(() => { if (nav) return tiroirOuvert(() => (nav = false)) })
  const route = $derived(router.current)
  const section = $derived(route.name === 'admin' ? route.section : undefined)
  const actif = $derived(adminSection(section, app.adminSections, aTraiter.lignes.length > 0))
  $effect(() => { if (route.name !== 'admin') router.remplacer(hrefs.admin(actif)) })
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && nav) nav = false }} />
<div class="app adm-seule" use:tiroirTactile={{ ouvert: () => nav, regler: (v) => (nav = v) }} data-nav={nav ? 'open' : 'closed'}>
  <div class="nav-drawer" role="presentation" onclick={(e) => { if ((e.target as HTMLElement).closest('a')) nav = false }}>
    <aside class="side">
      <div class="side-head"><h2>Administration</h2></div>
      <div class="side-list">
        {#each app.adminSections as s, i (s.id)}
          {#if s.groupe !== app.adminSections[i - 1]?.groupe}<div class="side-title">{s.groupe}</div>{/if}
          <a class="nav-item" class:active={actif === s.id} href={hrefs.admin(s.id)} aria-current={actif === s.id ? 'page' : undefined}>
            <Icon name={s.icon} size={16} /><span class="v-ell">{titreSection(s.label)}</span>
          </a>
        {/each}
      </div>
      <div class="adm-seule-pied">
        <p class="v-note">Ton compte n'a pas accès à la messagerie : seule l'administration est ouverte.</p>
        <Bouton variante="lien" onclick={() => logout()}>Se déconnecter</Bouton>
      </div>
    </aside>
  </div>
  <button class="scrim" aria-label="Fermer le menu" onclick={() => (nav = false)}></button>
  <main class="main" id="main" tabindex="-1">
    <Particules />
    <AdminSpace {section} />
  </main>
</div>

<style>
  .adm-seule { grid-template-columns: 272px minmax(0, 1fr); }
  .adm-seule-pied { display: flex; flex-direction: column; gap: 8px; padding: 12px 18px 18px; box-shadow: 0 -1px 0 var(--trait); }
  .adm-seule-pied p { margin: 0; }
  @media (max-width: 900px) { .adm-seule { grid-template-columns: minmax(0, 1fr); } }
</style>
