<script lang="ts">
  import { Icon } from '@plbls/ui-svelte'
  import { nouveautes, titreNote } from '../../lib/nouveautes.svelte'
  import { openSettings } from '../../lib/settings.svelte'
</script>

{#if nouveautes.derniere && !nouveautes.ecartee}
  <div class="nvn" role="status">
    <span class="nvn-ico" aria-hidden="true"><Icon name="etincelle" size={16} /></span>
    <span class="nvn-t">Nouveautés : <strong>{titreNote(nouveautes.derniere)}</strong>{#if nouveautes.unread > 1} et {nouveautes.unread - 1} autre{nouveautes.unread > 2 ? 's' : ''}{/if}</span>
    <span class="nvn-actions">
      <button class="v-btn sm" onclick={() => openSettings('nouveautes')}>Voir</button>
      <button class="v-btn sm ghost" onclick={() => (nouveautes.ecartee = true)}>Plus tard</button>
    </span>
  </div>
{/if}

<style>
  .nvn { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: var(--espace-2) 10px; padding: 10px 12px; border-radius: var(--r); background: var(--surface); box-shadow: inset 0 0 0 1.5px var(--rose); color: var(--encre); font-size: 13px; line-height: 1.35; }
  .nvn-ico { display: grid; place-items: center; width: 28px; height: 28px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); }
  .nvn-t { overflow-wrap: anywhere; }
  .nvn-actions { grid-column: 1 / -1; display: flex; gap: var(--espace-1); }
  .nvn-actions .v-btn:first-child { flex: 1; }
  @media (pointer: coarse) { .nvn-actions .v-btn { min-height: 44px; } }
</style>
