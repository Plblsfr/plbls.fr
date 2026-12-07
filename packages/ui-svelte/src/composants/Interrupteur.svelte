<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'type' | 'checked' | 'children' | 'onchange'> & {
    checked?: boolean
    onchange?: (coche: boolean) => void
    children: Snippet
  }

  let { checked = $bindable(false), onchange, class: classe = '', children, ...reste }: Props = $props()
</script>

<label class="plbls-toggle {classe}">
  <input class="plbls-toggle__input" type="checkbox" {...reste} bind:checked onchange={() => onchange?.(checked)} />
  <span class="plbls-toggle__piste"></span>
  <span class="plbls-toggle__texte">{@render children()}</span>
</label>
