<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'type' | 'checked' | 'children' | 'onchange'> & {
    checked?: boolean
    texteAvant?: boolean
    classeTexte?: string
    onchange?: (coche: boolean, champ: HTMLInputElement) => void
    children?: Snippet
    avant?: Snippet
  }

  let { checked = $bindable(false), texteAvant = false, classeTexte = '', onchange, class: classe = '', children, avant, ...reste }: Props = $props()
</script>

{#snippet texte()}
  {#if children}<span class="plbls-toggle__texte {classeTexte}">{@render children()}</span>{/if}
{/snippet}

<label class="plbls-toggle {classe}">
  {#if avant}{@render avant()}{/if}
  {#if texteAvant}{@render texte()}{/if}
  <input class="plbls-toggle__input" type="checkbox" {...reste} bind:checked onchange={(e) => onchange?.(checked, e.currentTarget)} />
  <span class="plbls-toggle__piste"></span>
  {#if !texteAvant}{@render texte()}{/if}
</label>
