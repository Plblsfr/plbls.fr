<script lang="ts" generics="T extends string | number | boolean | null">
  import Icon from './Icon.svelte'
  import type { OptionSegment as Option } from '../lib/types'

  type Props = {
    options: Option<T>[]
    valeur?: T
    label: string
    mode?: 'pressions' | 'onglets' | 'radios' | 'liens'
    apparence?: 'segment' | 'onglets' | 'puces'
    id?: string
    controle?: string
    class?: string
    onchange?: (valeur: T) => void
  }

  let { options, valeur = $bindable(), label, mode = 'pressions', apparence = 'segment', id, controle, class: classe = '', onchange }: Props = $props()

  let racine = $state<HTMLElement>()
  const role = $derived(mode === 'onglets' ? 'tablist' : mode === 'radios' ? 'radiogroup' : mode === 'liens' ? undefined : 'group')
  const itineraire = $derived(mode === 'onglets' || mode === 'radios')
  const conteneur = $derived(apparence === 'onglets' ? 'v-tabs' : apparence === 'puces' ? 'seg-puces' : 'v-seg')
  const elementClasse = $derived(apparence === 'puces' ? 'v-chip' : '')

  function choisir(o: Option<T>) {
    if (o.desactive || o.valeur === valeur) return
    valeur = o.valeur
    onchange?.(o.valeur)
  }

  function touche(e: KeyboardEvent) {
    if (!itineraire) return
    const pas = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0
    const actifs = options.filter((o) => !o.desactive)
    if (!actifs.length) return
    let cible: Option<T> | undefined
    if (pas) {
      const i = actifs.findIndex((o) => o.valeur === valeur)
      cible = actifs[(i + pas + actifs.length) % actifs.length]
    } else if (e.key === 'Home') cible = actifs[0]
    else if (e.key === 'End') cible = actifs[actifs.length - 1]
    if (!cible) return
    e.preventDefault()
    choisir(cible)
    racine?.querySelectorAll<HTMLElement>('[data-valeur]')[options.indexOf(cible)]?.focus()
  }

  const idDe = (o: Option<T>) => (id ? `${id}-${String(o.valeur)}` : undefined)
</script>

{#snippet contenu(o: Option<T>)}{#if o.icone}<Icon name={o.icone} size={15} />{/if}{o.label}{#if o.compte !== undefined && o.compte !== ''}{` · ${o.compte}`}{/if}{/snippet}

{#if mode === 'liens'}
  <nav bind:this={racine} class="{conteneur} {classe}" aria-label={label} {id}>
    {#each options as o (o.valeur)}
      <a class={elementClasse} data-valeur href={o.href} title={o.titre} aria-current={o.valeur === valeur ? 'page' : undefined}>{@render contenu(o)}</a>
    {/each}
  </nav>
{:else}
  <div bind:this={racine} class="{conteneur} {classe}" {role} aria-label={label} {id} tabindex="-1" onkeydown={touche}>
    {#each options as o (o.valeur)}
      {@const choisi = o.valeur === valeur}
      <button type="button" class={elementClasse} data-valeur id={idDe(o)} title={o.titre} disabled={o.desactive}
        role={mode === 'onglets' ? 'tab' : mode === 'radios' ? 'radio' : undefined}
        aria-selected={mode === 'onglets' ? choisi : undefined}
        aria-controls={mode === 'onglets' ? controle : undefined}
        aria-checked={mode === 'radios' ? choisi : undefined}
        aria-pressed={mode === 'pressions' ? choisi : undefined}
        tabindex={itineraire && !choisi ? -1 : undefined}
        onclick={() => choisir(o)}>{@render contenu(o)}</button>
    {/each}
  </div>
{/if}

<style>
  .seg-puces { display: flex; flex-wrap: wrap; gap: 6px; }
  [data-valeur] { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  div[tabindex='-1']:focus { outline: none; }
</style>
