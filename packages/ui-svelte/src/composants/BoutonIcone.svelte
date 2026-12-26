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
    nonLus?: number
    element?: HTMLButtonElement
  }

  let { icone, label, raccourci, titre, taille = 'md', tailleIcone, actif, nonLus = 0, type = 'button', class: classe = '', element = $bindable(), ...reste }: Props = $props()
  const px = $derived(tailleIcone ?? (taille === 'sm' ? 15 : taille === 'lg' ? 20 : 18))
  const s = $derived(nonLus > 1 ? 's' : '')
</script>

<button bind:this={element} {type} {...reste} class="v-ib {classe}" class:sm={taille === 'sm'} class:lg={taille === 'lg'} aria-label={nonLus ? `${label}, ${nonLus} message${s} non lu${s}` : label} title={titre ?? (raccourci ? `${label} (${raccourci})` : label)} aria-pressed={actif}>
  <Icon name={icone} size={px} />
  {#if nonLus}<span class="non-lus" aria-hidden="true">{nonLus > 99 ? '99+' : nonLus}</span>{/if}
</button>

<style>
  .v-ib:has(.non-lus) { position: relative; }
  .non-lus { position: absolute; top: 2px; right: -2px; display: grid; place-items: center; min-width: 18px; height: 18px; padding: 0 5px; box-sizing: border-box; border-radius: var(--r-p); background: var(--rose-fonce); color: var(--sur-rose-fonce); box-shadow: 0 0 0 2px var(--papier); font-family: var(--f-mono); font-size: var(--t-min); font-weight: 700; line-height: 1; }
</style>
