<script lang="ts">
  import { etatCopie, type Torrent } from './regie'

  let { torrents, onchoisir }: { torrents: Torrent[]; onchoisir?: (el: HTMLElement, t: Torrent) => void } = $props()
</script>

{#snippet copie(t: Torrent)}
  {@const etat = etatCopie(t)}
  <i class="ad-pt {etat.ton}"></i>{t.tracker ?? 'tracker injoignable'}<small>{etat.texte}</small>
{/snippet}

<ul class="rg-copies" aria-label="Trackers">
  {#each torrents as t (t.hash)}
    <li>
      {#if onchoisir}<button type="button" class="rg-copie" aria-haspopup="menu" onclick={(e) => onchoisir(e.currentTarget, t)}>{@render copie(t)}</button>
      {:else}<span class="rg-copie">{@render copie(t)}</span>{/if}
    </li>
  {/each}
</ul>

<style>
  .rg-copies { display: flex; flex-wrap: wrap; gap: 6px; min-width: 0; margin: 0; padding: 0; list-style: none; }
  .rg-copies li { min-width: 0; }
  .rg-copie { display: inline-flex; align-items: center; gap: 7px; min-height: 30px; padding: 3px 11px; border: 0; border-radius: var(--r-p); background: var(--papier-2); color: inherit; font: inherit; font-size: 14px; text-align: left; overflow-wrap: anywhere; }
  button.rg-copie { min-height: max(32px, var(--cible)); background: var(--surface); cursor: pointer; }
  button.rg-copie:hover { background: var(--surface-2); }
  button.rg-copie:focus-visible { outline: none; box-shadow: var(--anneau); }
  .rg-copie .ad-pt { width: 9px; height: 9px; }
  .rg-copie small { color: var(--gris); font-size: 13px; white-space: nowrap; }
</style>
