<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'

  type Props = Omit<HTMLInputAttributes, 'type' | 'value' | 'oninput'> & {
    valeur?: string
    label: string
    delai?: number
    effacable?: boolean
    arrondi?: boolean
    element?: HTMLInputElement
    oninput?: (valeur: string) => void
    onrecherche?: (valeur: string) => void
  }

  let { valeur = $bindable(''), label, delai = 0, effacable = true, arrondi = false, placeholder, class: classe = '', element = $bindable(), oninput, onrecherche, ...reste }: Props = $props()

  let minuterie: ReturnType<typeof setTimeout> | undefined

  function annoncer() {
    clearTimeout(minuterie)
    if (!onrecherche) return
    if (delai > 0) minuterie = setTimeout(() => onrecherche(valeur), delai)
    else onrecherche(valeur)
  }

  function saisie() {
    oninput?.(valeur)
    annoncer()
  }

  function effacer() {
    valeur = ''
    saisie()
    element?.focus()
  }

  $effect(() => () => clearTimeout(minuterie))
</script>

<label class="champ-recherche {classe}" class:arrondi>
  <span class="champ-recherche-icone" aria-hidden="true"><Icon name="cherche" size={16} /></span>
  <input bind:this={element} class="plbls-input" type="search" aria-label={label} placeholder={placeholder ?? label} autocomplete="off" spellcheck="false" {...reste} bind:value={valeur} oninput={saisie} />
  {#if effacable && valeur}<button type="button" class="champ-recherche-effacer" aria-label="Effacer la recherche" title="Effacer" onclick={effacer}><Icon name="x" size={14} /></button>{/if}
</label>

<style>
  .champ-recherche { position: relative; display: flex; align-items: center; min-width: 0; }
  .champ-recherche-icone { position: absolute; left: 12px; display: inline-flex; color: var(--gris-2); pointer-events: none; }
  .champ-recherche .plbls-input { width: 100%; height: 36px; min-height: max(36px, var(--cible)); padding-block: 0; padding-left: 36px; padding-right: 34px; font-size: 14px; }
  .champ-recherche .plbls-input:placeholder-shown { padding-right: 12px; }
  .champ-recherche .plbls-input::-webkit-search-cancel-button { display: none; }
  .arrondi .plbls-input { border-radius: var(--r-p); }
  .champ-recherche-effacer { position: absolute; right: 6px; display: inline-grid; place-items: center; width: max(26px, var(--cible)); height: max(26px, var(--cible)); padding: 0; border: 0; border-radius: var(--r-p); background: transparent; color: var(--gris); cursor: pointer; }
  .champ-recherche-effacer:hover { background: var(--papier-2); color: var(--encre); }
  .champ-recherche-effacer:focus-visible { outline: none; box-shadow: var(--anneau-in); }
</style>
