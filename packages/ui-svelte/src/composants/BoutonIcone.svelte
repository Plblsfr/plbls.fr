<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon, { type IconName } from './Icon.svelte'

  type Props = Omit<HTMLButtonAttributes, 'children'> & {
    icone: IconName
    label: string
    raccourci?: string
    titre?: string
    taille?: 'sm' | 'md' | 'lg'
    tailleIcone?: number
    actif?: boolean
    element?: HTMLButtonElement
  }

  let { icone, label, raccourci, titre, taille = 'md', tailleIcone, actif, type = 'button', class: classe = '', element = $bindable(), ...reste }: Props = $props()
  const px = $derived(tailleIcone ?? (taille === 'sm' ? 15 : taille === 'lg' ? 20 : 18))
</script>

<button bind:this={element} {type} {...reste} class="v-ib {classe}" class:sm={taille === 'sm'} class:lg={taille === 'lg'} aria-label={label} title={titre ?? (raccourci ? `${label} (${raccourci})` : label)} aria-pressed={actif}>
  <Icon name={icone} size={px} />
</button>
