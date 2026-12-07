<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = {
    icone?: IconName
    actif?: boolean
    contour?: boolean
    titre?: string
    labelRetirer?: string
    class?: string
    onclick?: () => void
    onretirer?: () => void
    children: Snippet
  }

  let { icone, actif, contour = false, titre, labelRetirer = 'Retirer', class: classe = '', onclick, onretirer, children }: Props = $props()
</script>

{#snippet corps()}
  {#if icone}<Icon name={icone} size={14} />{/if}
  <span class="puce-texte">{@render children()}</span>
{/snippet}

{#if onclick}
  <button type="button" class="v-chip {classe}" class:line={contour} title={titre} aria-pressed={actif} {onclick}>{@render corps()}</button>
{:else}
  <span class="v-chip {classe}" class:line={contour} class:on={actif} title={titre}>
    {@render corps()}
    {#if onretirer}<button type="button" class="puce-retirer" aria-label={labelRetirer} title={labelRetirer} onclick={onretirer}><Icon name="x" size={12} /></button>{/if}
  </span>
{/if}

<style>
  .puce-texte { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .puce-retirer { display: inline-grid; place-items: center; width: 18px; height: 18px; margin-right: -4px; padding: 0; border: 0; border-radius: var(--r-p); background: transparent; color: var(--gris); cursor: pointer; }
  .puce-retirer:hover { background: var(--papier-3); color: var(--encre); }
  .puce-retirer:focus-visible { outline: none; box-shadow: var(--anneau-in); }
</style>
