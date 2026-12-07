<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = Omit<HTMLButtonAttributes, 'children'> & {
    variante?: 'plein' | 'contour' | 'discret' | 'lien' | 'rose'
    danger?: boolean
    compact?: boolean
    bloc?: boolean
    occupe?: boolean
    icone?: IconName
    element?: HTMLButtonElement
    children: Snippet
  }

  let { variante = 'plein', danger = false, compact = false, bloc = false, occupe = false, icone, type = 'button', disabled, class: classe = '', element = $bindable(), children, ...reste }: Props = $props()
</script>

<button bind:this={element} {type} {...reste} class="plbls-button {classe}" class:plbls-button--contour={variante === 'contour'} class:plbls-button--discret={variante === 'discret'} class:plbls-button--lien={variante === 'lien'} class:v-rose={variante === 'rose'} class:plbls-button--danger={danger} class:plbls-button--compact={compact} class:plbls-button--block={bloc} class:is-busy={occupe} disabled={disabled || occupe} aria-busy={occupe || undefined}>
  {#if icone}<Icon name={icone} size={compact ? 15 : 16} />{/if}
  {@render children()}
</button>
