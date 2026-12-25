<script lang="ts" generics="T extends PersonneProposee">
  import type { Snippet } from 'svelte'
  import { filtrerPersonnes, type PersonneProposee } from '../lib/personnes'
  import ChampRecherche from './ChampRecherche.svelte'
  import Icon from './Icon.svelte'

  const MAX = 100

  let { gens, label, placeholder = 'Nom ou pseudo', choix = $bindable([]), multiple = false, recherche = $bindable(''), filtrer = true, action, occupe = '', desactive = false, vide = 'Personne pour l’instant.', introuvable = 'Personne de ce nom.', photo, onchoix, element = $bindable(), ...reste }: {
    gens: T[]
    label: string
    placeholder?: string
    choix?: string[]
    multiple?: boolean
    recherche?: string
    filtrer?: boolean
    action?: string
    occupe?: string
    desactive?: boolean
    vide?: string
    introuvable?: string
    photo: Snippet<[T]>
    onchoix?: (personne: T) => void
    element?: HTMLInputElement
    id?: string
    autofocus?: boolean
    maxlength?: number
  } = $props()

  const uid = $props.id()
  let liste = $state<HTMLUListElement>()
  let active = $state(-1)
  const trouves = $derived(filtrer ? filtrerPersonnes(gens, recherche) : gens)
  const proposes = $derived(trouves.slice(0, MAX))
  const courant = $derived(Math.min(active, proposes.length - 1))
  const choisis = $derived(multiple ? gens.filter((p) => choix.includes(p.cle)) : [])
  const bloque = $derived(desactive || !!occupe)

  function choisir(p: T) {
    if (bloque) return
    if (multiple) choix = choix.includes(p.cle) ? choix.filter((c) => c !== p.cle) : [...choix, p.cle]
    else choix = [p.cle]
    onchoix?.(p)
  }

  function saisie(texte: string) {
    active = texte.trim() ? 0 : -1
    if (multiple || !filtrer || !choix.length) return
    const restent = filtrerPersonnes(gens, texte).slice(0, MAX).map((p) => p.cle)
    choix = choix.filter((c) => restent.includes(c))
  }

  function aller(i: number) {
    active = i
    liste?.querySelector(`#${CSS.escape(`${uid}-${i}`)}`)?.scrollIntoView?.({ block: 'nearest' })
  }

  function onkeydown(e: KeyboardEvent) {
    const n = proposes.length
    if (e.isComposing) return
    if (e.key === 'Escape' && recherche) {
      e.preventDefault()
      e.stopPropagation()
      recherche = ''
      active = -1
    } else if (!n) return
    else if (e.key === 'ArrowDown') { e.preventDefault(); aller((courant + 1) % n) }
    else if (e.key === 'ArrowUp') { e.preventDefault(); aller(courant <= 0 ? n - 1 : courant - 1) }
    else if (e.key === 'PageDown') { e.preventDefault(); aller(Math.min(n - 1, courant + 6)) }
    else if (e.key === 'PageUp') { e.preventDefault(); aller(Math.max(0, courant - 6)) }
    else if (e.key === 'Enter' && courant >= 0) { e.preventDefault(); choisir(proposes[courant]) }
  }
</script>

<div class="choix-personne">
  <ChampRecherche {...reste} {label} {placeholder} bind:valeur={recherche} bind:element aria-controls="{uid}-liste" aria-autocomplete="list" aria-activedescendant={courant >= 0 ? `${uid}-${courant}` : undefined} oninput={saisie} {onkeydown} />
  {#if choisis.length}<p class="cp-note">{choisis.length > 1 ? `${choisis.length} personnes : ` : ''}{choisis.map((p) => p.nom).join(', ')}</p>{/if}
  {#if proposes.length}
    <ul bind:this={liste} class="cp-liste" id="{uid}-liste" role="listbox" aria-label={label} aria-multiselectable={multiple || undefined}>
      {#each proposes as p, i (p.cle)}
        {#if p.groupe && p.groupe !== proposes[i - 1]?.groupe}<li class="cp-groupe" role="presentation">{p.groupe}</li>{/if}
        {@const pris = choix.includes(p.cle)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="{uid}-{i}" class="cp-personne" class:courant={i === courant} class:pris role="option" tabindex="-1" aria-selected={pris} aria-disabled={bloque || undefined} onpointerdown={(e) => { if (e.pointerType === 'mouse') e.preventDefault() }} onclick={() => { active = i; choisir(p) }}>
          {@render photo(p)}
          <span class="cp-texte">
            <span class="cp-noms"><b class="v-ell">{p.nom}</b>{#if p.pseudo && p.pseudo !== p.nom}<span class="cp-pseudo v-ell">{p.pseudo}</span>{/if}</span>
            {#if p.detail}<span class="cp-detail v-ell">{p.detail}</span>{/if}
          </span>
          {#if action}<span class="cp-action">{occupe === p.cle ? '…' : action}</span>
          {:else if pris}<Icon name="ok" size={18} />{/if}
        </li>
      {/each}
    </ul>
    {#if trouves.length > MAX}<p class="cp-note">Écris un nom pour voir les {trouves.length - MAX} autres.</p>{/if}
  {:else}
    <p class="cp-note" role="status">{recherche.trim() ? introuvable : vide}</p>
  {/if}
</div>

<style>
  .choix-personne { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .choix-personne :global(.champ-recherche .plbls-input) { height: 44px; }
  .cp-liste { display: flex; flex-direction: column; gap: 2px; max-height: min(300px, 45dvh); margin: 0; padding: 2px; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; list-style: none; }
  .cp-groupe { padding: 10px 10px 4px; color: var(--gris); font-size: 13px; }
  .cp-personne { display: flex; align-items: center; gap: 12px; flex: none; min-height: 48px; padding: 6px 10px; border-radius: var(--r-s); color: var(--encre); font-size: 15px; cursor: pointer; }
  .cp-personne:hover, .cp-personne.courant { background: var(--papier-2); }
  .cp-personne.courant { box-shadow: inset 0 0 0 1px var(--trait-fort); }
  .cp-personne.pris { background: var(--rose-doux); box-shadow: inset 0 0 0 2px var(--encre); }
  .cp-personne[aria-disabled='true'] { cursor: progress; opacity: 0.6; }
  .cp-texte { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  .cp-noms { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .cp-noms b { flex: 0 1 auto; min-width: 0; font-weight: 600; }
  .cp-pseudo { flex: 0 1 auto; min-width: 0; color: var(--gris); font-size: 13px; }
  .cp-detail { color: var(--gris); font-size: 13px; }
  .cp-action { flex: none; color: var(--gris); font-size: 14px; }
  .cp-note { margin: 0; color: var(--gris); font-size: 14px; }
</style>
