<script lang="ts">
  import { ConfirmModal, Icon } from '@plbls/ui-svelte'
  import Admin from './Admin.svelte'
  import Statut from './Statut.svelte'

  const admin = location.pathname === '/admin'
</script>

<div class="page">
  <header>
    <a class="marque" href="/"><Icon name="plbls" size={36} /><span>plbls</span></a>
    <nav>{#if admin}<a href="/">Voir la page d’état</a>{:else}<a href="/admin">Administration</a>{/if}</nav>
  </header>
  <main>{#if admin}<Admin />{:else}<Statut />{/if}</main>
</div>
<ConfirmModal />

<style>
  header { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
  .marque { display: inline-flex; align-items: center; gap: 10px; color: var(--encre); font-family: var(--f-titre); font-size: 22px; font-weight: 700; letter-spacing: -0.03em; text-decoration: none; }
  nav a { color: var(--gris); font-size: 14px; text-underline-offset: 3px; }
  nav a:hover { color: var(--encre); }
  a:focus-visible { outline: var(--focus); outline-offset: 4px; border-radius: var(--r-xs); }
</style>
