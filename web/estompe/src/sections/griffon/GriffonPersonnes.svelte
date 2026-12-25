<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import PersonneCompte from '../../components/PersonneCompte.svelte'
  import { enumerer } from '../../lib/format'
  import { app } from '../../lib/store.svelte'
  import type { Genre, Role } from './api'
  import { griffon } from './griffon.svelte'

  let { genre, id, role, onpartager }: { genre: Genre; id: string; role: Role; onpartager: () => void } = $props()

  const recu = $derived(role === 'owner' ? undefined : griffon.recu(genre, id))
  const donnes = $derived(role === 'owner' ? griffon.donnes(genre, id) : [])
  const e = $derived(genre === 'note' ? 'e' : '')
</script>

{#if recu}
  <p class="grf-gens">Partagé{e} par <PersonneCompte sub={recu.owner} nom={recu.owner_name || 'quelqu’un'} /></p>
{:else if donnes.length}
  <button type="button" class="grf-gens grf-gens--lien" onclick={onpartager}><Icon name="gens" size={16} />Partagé{e} avec {enumerer(donnes.map((p) => app.nomDuCompte(p.account, p.name || p.email)))}</button>
{/if}

<style>
  .grf-gens { display: flex; align-items: center; gap: 8px; min-width: 0; margin: 0; color: var(--gris); font-size: 14px; }
  .grf-gens--lien { align-self: flex-start; max-width: 100%; min-height: 32px; padding: 0; border: 0; background: none; font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .grf-gens--lien:hover { color: var(--encre); text-decoration: underline; }
  .grf-gens--lien:focus-visible { outline: none; border-radius: var(--r-xs); box-shadow: var(--anneau); }
  @media (pointer: coarse) { .grf-gens--lien { min-height: 44px; } }
</style>
