<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import { ctx, type MenuItem } from '../../lib/ctxmenu.svelte'
  import type { Dossier } from './api'
  import GriffonArbre from './GriffonArbre.svelte'
  import { griffon } from './griffon.svelte'
  import { hrefDossier } from './vues'

  let { parent, racines, niveau = 0, actif, ouverts, menu }: { parent: string | null; racines?: Dossier[]; niveau?: number; actif: string | null; ouverts: Record<string, boolean>; menu: (d: Dossier) => MenuItem[] } = $props()

  const dossiers = $derived(racines ?? (parent === null ? griffon.sousDossiers(null) : Object.values(griffon.dossiers).filter((d) => !d.deleted_at && d.parent_id === parent).sort((a, b) => a.name.localeCompare(b.name, 'fr'))))
  const aDesEnfants = (id: string) => Object.values(griffon.dossiers).some((d) => !d.deleted_at && d.parent_id === id)
  const compte = (id: string) => griffon.liste.filter((n) => !n.deleted_at && n.folder_id === id).length
</script>

{#if dossiers.length}
  <ul class="grf-arbre" role={niveau ? 'group' : undefined}>
    {#each dossiers as d (d.id)}
      {@const enfants = aDesEnfants(d.id)}
      {@const ouvert = !!ouverts[d.id]}
      <li>
        <div class="grf-arbre-ligne" class:active={actif === d.id} style:--niveau={niveau} use:ctx={() => menu(d)}>
          {#if enfants}
            <button class="grf-deplier" type="button" aria-expanded={ouvert} aria-label={ouvert ? `Replier ${d.name}` : `Déplier ${d.name}`} onclick={() => (ouverts[d.id] = !ouvert)}><Icon name={ouvert ? 'bas' : 'droite'} size={12} /></button>
          {:else}<span class="grf-deplier" aria-hidden="true"></span>{/if}
          <a class="nav-item grow" href={hrefDossier(d.id)} aria-current={actif === d.id ? 'page' : undefined}>
            <Icon name="dossier" size={16} /><span class="grow truncate">{d.name}</span>
            {#if d.role !== 'owner'}<Icon name="gens" size={12} />{/if}
            <small class="grf-compte">{compte(d.id) || ''}</small>
          </a>
        </div>
        {#if enfants && ouvert}<GriffonArbre parent={d.id} niveau={niveau + 1} {actif} {ouverts} {menu} />{/if}
      </li>
    {/each}
  </ul>
{/if}
