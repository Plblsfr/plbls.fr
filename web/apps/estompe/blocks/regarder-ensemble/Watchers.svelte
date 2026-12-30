<script lang="ts">
  import { fermableParRetour } from '../../../../socle/lib/retour'
  import { Icon } from '@plbls/ui-svelte'
  import Avatar from '../../components/Avatar.svelte'

  let { list }: { list: { id: string; name: string }[] } = $props()
  let open = $state(false)
  $effect(() => { if (open) return fermableParRetour(() => (open = false)) })
</script>

{#if list.length}
  <span class="watchers">
    <button class="watchers-btn" aria-expanded={open} aria-label="{list.length} spectateur{list.length > 1 ? 's' : ''}" title={list.map((w) => w.name).join(', ')} onclick={(e) => { e.stopPropagation(); open = !open }} ondblclick={(e) => e.stopPropagation()}>
      <Icon name="eye" size={13} /> {list.length}
    </button>
    {#if open}
      <ul class="watchers-list" aria-label="Spectateurs">
        {#each list as w (w.id)}<li class="row"><Avatar pseudo={w.name} userId={w.id} size="sm" /><span class="v-ell">{w.name}</span></li>{/each}
      </ul>
    {/if}
  </span>
{/if}
