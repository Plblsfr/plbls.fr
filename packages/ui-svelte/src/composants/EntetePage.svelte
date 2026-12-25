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
  let etalee = $state(false)
  let champ = $state<HTMLInputElement>()
  let loupe = $state<HTMLButtonElement>()
  const lanceur = $derived(recherche && 'ouvrir' in recherche ? recherche : undefined)
  const filtre = $derived(recherche && !('ouvrir' in recherche) ? recherche : undefined)
  const montree = $derived(!!filtre && (ouverte || etalee))

  $effect(() => {
    void titre
    if (!filtre?.valeur) etalee = false
    else if (ouverte || loupe?.offsetParent) etalee = true
  })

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
    <div class="entete-titre" data-titre={titre}>
      <h1 tabindex="-1" title={titre}>{titre}</h1>
      {#if detail}<div class="entete-detail">{#if typeof detail === 'string'}{detail}{:else}{@render detail()}{/if}</div>{/if}
    </div>
    {#if outils}<div class="entete-outils">{@render outils()}</div>{/if}
    {#if recherche}
      <div class="entete-recherche" class:entete-recherche--large={!action}>
        {#if filtre}
          {@const { onfermer: _, onkeydown, ...reste } = filtre}
          <BoutonIcone icone="gauche" label="Fermer la recherche" class="entete-fermer" onclick={fermer} />
          <ChampRecherche {...reste} arrondi bind:element={champ} onkeydown={(e) => { onkeydown?.(e); if (e.key === 'Escape' && ouverte) { e.preventDefault(); fermer() } }} />
        {:else if lanceur}
          <button type="button" class="entete-lanceur" aria-keyshortcuts={lanceur.raccourci?.replace('Ctrl ', 'Control+')} onclick={lanceur.ouvrir}>
            <Icon name="cherche" size={16} /><span class="v-ell">{lanceur.label}</span>{#if lanceur.raccourci}<kbd class="v-kbd" aria-hidden="true">{lanceur.raccourci}</kbd>{/if}
          </button>
        {/if}
        <BoutonIcone icone="cherche" label="Ouvrir la recherche" class="entete-loupe" bind:element={loupe} onclick={ouvrir} />
      </div>
    {/if}
  </div>
  {#if action}<div class="entete-action">{@render action()}</div>{/if}
</header>

<style>
  .entete { --champ: clamp(200px, 22vw, 320px); --bouton: 176px; flex: none; display: flex; align-items: center; gap: 10px; padding: var(--entete-haut, env(safe-area-inset-top)) var(--espace-6) 0; background: var(--papier); box-shadow: 0 1px 0 var(--trait); }
  .entete-bande { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: var(--entete-hauteur, 60px); }
  .entete :global(:is(.entete-menu, .entete-loupe, .entete-fermer)) { display: none; }
  .entete :global(.entete-retour) { flex: none; margin-left: -8px; }
  .entete-titre { flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column; }
  .entete-titre::before { content: attr(data-titre); height: 0; max-width: 480px; padding-right: 2px; overflow: hidden; visibility: hidden; white-space: nowrap; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.03em; }
  .entete-titre > * { contain: inline-size; }
  h1 { display: -webkit-box; margin: 0; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow-wrap: anywhere; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.03em; line-height: 1.2; }
  .entete-titre:has(.entete-detail) h1 { -webkit-line-clamp: 1; line-clamp: 1; }
  h1:focus { outline: none; }
  .entete-titre h1:focus { -webkit-line-clamp: none; line-clamp: none; }
  .entete-detail { overflow: hidden; font-size: 14px; line-height: 1.3; color: var(--gris); white-space: nowrap; text-overflow: ellipsis; }
  .entete-outils { flex: none; display: flex; align-items: center; gap: var(--espace-1); }
  .entete-recherche { flex: 0 1000 var(--champ); min-width: 40px; display: flex; align-items: center; justify-content: flex-end; gap: 6px; container-type: inline-size; }
  .entete-recherche--large { flex-basis: calc(var(--champ) + var(--bouton) + 10px); }
  .entete-recherche > :global(.champ-recherche) { flex: 1; min-width: 0; }
  @container (max-width: 159.98px) {
    .entete-recherche > :global(:not(.entete-loupe)) { display: none; }
    .entete-recherche > :global(.entete-loupe) { display: inline-grid; }
  }
  .entete--cherche .entete-recherche { flex: 1; }
  .entete--cherche :global(.entete-fermer) { display: inline-grid; }
  .entete--cherche .entete-bande > :global(:not(.entete-recherche)), .entete--cherche .entete-action { display: none; }
  .entete-recherche :global(.champ-recherche .plbls-input) { height: 40px; min-height: 40px; }
  .entete-lanceur { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; height: 40px; padding: 0 10px 0 12px; border: 1px solid var(--trait-fort); border-radius: var(--r-p); background: var(--surface); color: var(--gris); font: inherit; font-size: 14px; text-align: left; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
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
  @media (max-width: 900px) {
    .entete { padding-left: var(--espace-2); }
    .entete-bande { gap: 6px; }
    :is(.entete-bande, .entete-recherche) > :global(.v-ib) { flex: none; width: 44px; height: 44px; }
    .entete-recherche { min-width: 44px; }
    .entete :global(.entete-menu) { display: inline-grid; }
    .entete :global(.entete-retour) { margin-left: 0; }
  }
  @media (max-width: 720px) {
    .entete { display: contents; }
    .entete-bande { flex: none; padding: var(--entete-haut, env(safe-area-inset-top)) var(--espace-2) 0; background: var(--papier); box-shadow: 0 1px 0 var(--trait); }
    .entete-titre { padding-left: 2px; }
    .entete-recherche { flex: 0 0 44px; }
    .entete--cherche .entete-recherche { flex: 1; padding-right: 4px; }
    .entete--cherche .entete-recherche :global(.plbls-input) { height: 44px; }
    .entete-action { order: 1; width: auto; justify-content: center; padding: 8px var(--espace-4) calc(10px + var(--bas, env(safe-area-inset-bottom))); background: var(--papier); box-shadow: 0 -1px 0 var(--trait); }
    .entete-action > :global(*) { max-width: 480px; min-height: 48px; font-size: 15px; }
  }
  @media (max-width: 360px) {
    .entete-outils > :global(.plbls-button:has(svg)) { width: 44px; min-width: 44px; height: 44px; padding: 0; gap: 0; font-size: 0; }
  }
</style>
