<script lang="ts" module>
  import type { ComponentProps } from 'svelte'
  import ChampRecherche from './ChampRecherche.svelte'

  export type RechercheEntete = Omit<ComponentProps<typeof ChampRecherche>, 'arrondi' | 'element'> & { onfermer?: () => void }
  export type RechercheOuvrir = { label: string; raccourci?: string; ouvrir: () => void }
  export type RetourEntete = { label: string; href?: string; vers?: string; onclick?: () => void }
</script>

<script lang="ts">
  import { flushSync, type Snippet } from 'svelte'
  import BoutonIcone from './BoutonIcone.svelte'
  import Icon from './Icon.svelte'
  import { fermableParRetour } from '../lib/retour'

  type Props = {
    titre: string
    onmenu?: () => void
    nonLus?: number
    retour?: RetourEntete
    detail?: string | Snippet
    outils?: Snippet
    recherche?: RechercheEntete | RechercheOuvrir
    action?: Snippet
  }

  let { titre, onmenu, nonLus, retour, detail, outils, recherche, action }: Props = $props()

  let ouverte = $state(false)
  let champ = $state<HTMLInputElement>()
  let loupe = $state<HTMLButtonElement>()
  const lanceur = $derived(recherche && 'ouvrir' in recherche ? recherche : undefined)
  const filtre = $derived(recherche && !('ouvrir' in recherche) ? recherche : undefined)
  const montree = $derived(!!filtre && (ouverte || !!filtre.valeur))

  function ouvrir() {
    if (lanceur) { lanceur.ouvrir(); return }
    flushSync(() => (ouverte = true))
    champ?.focus()
  }

  function fermer() {
    const f = filtre
    const valeur = champ?.value
    if (valeur) {
      champ!.value = ''
      champ!.dispatchEvent(new Event('input', { bubbles: true }))
    }
    flushSync(() => (ouverte = false))
    f?.onfermer?.()
    loupe?.focus()
  }

  $effect(() => (ouverte ? fermableParRetour(fermer) : undefined))
  $effect(() => {
    void titre
    return () => (ouverte = false)
  })
</script>

<header class="entete" class:entete--cherche={montree}>
  <div class="entete-bande">
    {#if onmenu}<BoutonIcone icone="menu" label="Menu" {nonLus} class="entete-menu" onclick={onmenu} />{/if}
    {#if retour?.href}<a class="v-ib entete-retour" href={retour.href} data-retour={retour.vers ?? ''} aria-label={retour.label} title={retour.label} onclick={retour.onclick}><Icon name="gauche" size={18} /></a>
    {:else if retour}<BoutonIcone icone="gauche" label={retour.label} class="entete-retour" onclick={retour.onclick} />{/if}
    <div class="entete-titre">
      <h1 tabindex="-1" title={titre}>{titre}</h1>
      {#if detail}<div class="entete-detail">{#if typeof detail === 'string'}{detail}{:else}{@render detail()}{/if}</div>{/if}
    </div>
    {#if outils}<div class="entete-outils">{@render outils()}</div>{/if}
    {#if filtre}
      {@const { onfermer: _, onkeydown, ...reste } = filtre}
      <div class="entete-recherche" class:entete-recherche--large={!action}>
        <BoutonIcone icone="gauche" label="Fermer la recherche" class="entete-fermer" onclick={fermer} />
        <ChampRecherche {...reste} arrondi bind:element={champ} onkeydown={(e) => { onkeydown?.(e); if (e.key === 'Escape' && ouverte) { e.preventDefault(); fermer() } }} />
      </div>
    {:else if lanceur}
      <button type="button" class="entete-recherche entete-lanceur" class:entete-recherche--large={!action} aria-keyshortcuts={lanceur.raccourci?.replace('Ctrl ', 'Control+')} onclick={lanceur.ouvrir}>
        <Icon name="cherche" size={16} /><span class="v-ell">{lanceur.label}</span>{#if lanceur.raccourci}<kbd class="v-kbd" aria-hidden="true">{lanceur.raccourci}</kbd>{/if}
      </button>
    {/if}
    {#if recherche}<BoutonIcone icone="cherche" label="Ouvrir la recherche" class="entete-loupe" bind:element={loupe} onclick={ouvrir} />{/if}
  </div>
  {#if action}<div class="entete-action">{@render action()}</div>{/if}
</header>

<style>
  .entete { --champ: clamp(200px, 22vw, 320px); --bouton: 176px; flex: none; display: flex; align-items: center; gap: 10px; padding: var(--entete-haut, env(safe-area-inset-top)) var(--espace-6) 0; background: var(--papier); box-shadow: 0 1px 0 var(--trait); }
  .entete-bande { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: var(--entete-hauteur, 60px); }
  .entete :global(:is(.entete-menu, .entete-loupe, .entete-fermer)) { display: none; }
  .entete :global(.entete-retour) { flex: none; margin-left: -8px; }
  .entete-titre { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  h1 { display: -webkit-box; margin: 0; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow-wrap: anywhere; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.03em; line-height: 1.2; }
  .entete-titre:has(.entete-detail) h1 { -webkit-line-clamp: 1; line-clamp: 1; }
  h1:focus { outline: none; }
  .entete-titre h1:focus { -webkit-line-clamp: none; line-clamp: none; }
  .entete-detail { overflow: hidden; font-size: 12.5px; line-height: 1.3; color: var(--gris); white-space: nowrap; text-overflow: ellipsis; }
  .entete-outils { flex: none; display: flex; align-items: center; gap: var(--espace-1); }
  .entete-recherche { flex: none; width: var(--champ); }
  .entete-recherche--large { width: calc(var(--champ) + var(--bouton) + 10px); }
  .entete-recherche :global(.champ-recherche .plbls-input) { height: 40px; min-height: 40px; }
  .entete-recherche :global(.plbls-input:placeholder-shown) { text-overflow: ellipsis; }
  .entete-lanceur { display: flex; align-items: center; gap: 10px; height: 40px; padding: 0 10px 0 12px; border: 1px solid var(--trait-fort); border-radius: var(--r-p); background: var(--surface); color: var(--gris); font: inherit; font-size: 14px; text-align: left; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .entete-lanceur span { flex: 1; min-width: 0; }
  .entete-lanceur:hover { background: var(--papier-2); color: var(--encre); }
  .entete-lanceur:focus-visible { outline: none; box-shadow: var(--anneau); }
  .entete-action { flex: none; width: var(--bouton); display: flex; }
  .entete-action > :global(*) { flex: 1; min-width: 0; padding-inline: 12px; white-space: nowrap; }

  @media (max-width: 1100px) {
    .entete { --champ: 180px; }
    .entete-lanceur :global(:is(kbd, .v-kbd)) { display: none; }
    .entete-outils > :global(.plbls-button:has(svg):not(:only-child)) { width: 44px; min-width: 44px; height: 44px; padding: 0; gap: 0; font-size: 0; }
  }
  @media (min-width: 721px) and (max-width: 1100px) {
    .entete:has(:global(.entete-retour)):has(.entete-outils):has(.entete-action) .entete-lanceur { display: none; }
    .entete:has(:global(.entete-retour)):has(.entete-outils):has(.entete-action):has(.entete-lanceur) :global(.entete-loupe) { display: inline-grid; }
  }
  @media (max-width: 900px) {
    .entete { padding-left: var(--espace-2); }
    .entete-bande { gap: 6px; }
    .entete-bande > :global(.v-ib) { flex: none; width: 44px; height: 44px; }
    .entete :global(.entete-menu) { display: inline-grid; }
    .entete :global(.entete-retour) { margin-left: 0; }
  }
  @media (max-width: 720px) {
    .entete { display: contents; }
    .entete-bande { flex: none; padding: var(--entete-haut, env(safe-area-inset-top)) var(--espace-2) 0; background: var(--papier); box-shadow: 0 1px 0 var(--trait); }
    .entete-titre { padding-left: 2px; }
    .entete :global(.entete-loupe) { display: inline-grid; }
    .entete-recherche { display: none; }
    .entete--cherche .entete-recherche { flex: 1; width: auto; display: flex; align-items: center; gap: 6px; padding-right: 4px; }
    .entete--cherche .entete-recherche > :global(.champ-recherche) { flex: 1; }
    .entete--cherche .entete-recherche :global(.plbls-input) { height: 44px; }
    .entete--cherche :global(.entete-fermer) { display: inline-grid; }
    .entete--cherche .entete-bande > :global(:not(.entete-recherche)), .entete--cherche .entete-action { display: none; }
    .entete-action { order: 1; width: auto; justify-content: center; padding: 8px var(--espace-4) calc(10px + var(--bas, env(safe-area-inset-bottom))); background: var(--papier); box-shadow: 0 -1px 0 var(--trait); }
    .entete-action > :global(*) { max-width: 480px; min-height: 48px; font-size: 15px; }
  }
  @media (max-width: 360px) {
    .entete-outils > :global(.plbls-button:has(svg)) { width: 44px; min-width: 44px; height: 44px; padding: 0; gap: 0; font-size: 0; }
  }
</style>
