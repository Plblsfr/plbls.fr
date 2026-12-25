<script lang="ts" module>
  import type { IconName } from './Icon.svelte'

  export type PageReglages = { id: string; label: string; icone: IconName; badge?: string | number; detail?: string }

  export const reglagesEnListe = () => typeof matchMedia === 'function' && matchMedia('(max-width: 700px)').matches
</script>

<script lang="ts">
  import { tick, type Snippet } from 'svelte'
  import type { Action } from 'svelte/action'
  import Bouton from './Bouton.svelte'
  import BoutonIcone from './BoutonIcone.svelte'
  import Icon from './Icon.svelte'
  import { surcoucheOuverte } from '../lib/focus'

  type Props = {
    titre: string
    role?: 'dialog' | 'region'
    pages: PageReglages[]
    courante: string
    enPage: boolean
    titrePage: string
    onchoisir: (id: string) => void
    onliste: () => void
    onfermer: () => void
    labelFermer?: string
    plein?: boolean
    defile?: Action<HTMLElement>
    class?: string
    avant?: Snippet
    suite?: Snippet
    pied?: Snippet
    note?: Snippet
    barre?: Snippet
    children: Snippet
  }

  let {
    titre, role = 'dialog', pages, courante, enPage, titrePage, onchoisir, onliste, onfermer,
    labelFermer = 'Fermer les paramètres', plein = false, defile, class: classe = '', avant, suite, pied, note, barre, children,
  }: Props = $props()

  const place: Action<HTMLElement> = (noeud) => defile?.(noeud)

  $effect(() => {
    if (!barre) return
    void tick().then(() => {
      const actif = document.activeElement
      if (actif?.matches('input, textarea')) actif.scrollIntoView({ block: 'nearest' })
    })
  })

  function touche(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    const t = e.target
    if (t instanceof HTMLInputElement && t.type === 'search' && t.value) return
    if (surcoucheOuverte()) return
    e.preventDefault()
    onfermer()
  }
</script>

<svelte:window onkeydown={touche} />

<div class="v-reglages {classe}" {role} aria-modal={role === 'dialog' ? 'false' : undefined} aria-label={titre} data-view={enPage ? 'page' : 'list'} tabindex="-1" {@attach (n) => n.focus({ preventScroll: true })}>
  <nav class="p-nav" aria-label="Catégories de réglages">
    <div class="p-nav-h">
      <span class="p-nav-titre v-ell">{titre}</span>
      <BoutonIcone icone="x" label={labelFermer} class="p-nav-fermer" onclick={onfermer} />
    </div>
    {#if avant}{@render avant()}{/if}
    <div class="p-onglets">
      {#each pages as p (p.id)}
        <button type="button" class="p-onglet" class:on={courante === p.id} aria-current={courante === p.id ? 'page' : undefined} onclick={() => onchoisir(p.id)}>
          <Icon name={p.icone} size={18} />
          <span class="p-onglet-txt"><span>{p.label}{#if p.badge} <span class="plbls-badge">{p.badge}</span>{/if}</span>{#if p.detail}<span class="p-onglet-detail v-ell">{p.detail}</span>{/if}</span>
          <span class="p-onglet-suite" aria-hidden="true"><Icon name="droite" size={16} /></span>
        </button>
      {/each}
      {#if suite}{@render suite()}{/if}
    </div>
    {#if pied}<div class="p-pied">{@render pied()}</div>{/if}
  </nav>

  <div class="p-page">
    <header class="p-top">
      <Bouton variante="discret" compact class="p-retour" onclick={onliste}><span>‹</span><span class="p-court">{titre}</span></Bouton>
      <h1 class="p-titre v-ell">{titrePage}</h1>
      {#if note}<span class="v-note p-note">{@render note()}</span>{/if}
      <Bouton variante="contour" compact class="p-fermer" onclick={onfermer}><Icon name="x" size={16} /><span class="p-court">Fermer</span></Bouton>
    </header>
    <div class="p-corps" class:plein use:place>{@render children()}</div>
    {#if barre}<div class="p-barre">{@render barre()}</div>{/if}
  </div>
</div>

<style>
  .v-reglages { flex: 1; display: grid; grid-template-columns: 240px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); min-width: 0; min-height: 0; height: 100%; background: var(--papier); color: var(--encre); outline: none; }
  .p-nav { display: flex; flex-direction: column; min-height: 0; overflow-y: auto; padding: 0 12px 12px; background: var(--papier-2); box-shadow: 1px 0 0 var(--trait); }
  .p-nav-h { flex: none; display: flex; align-items: center; gap: 8px; min-height: 60px; margin: 0 -12px 12px; padding: env(safe-area-inset-top) 12px 0 18px; border-bottom: 1px solid var(--trait); }
  .p-nav-titre { flex: 1; min-width: 0; font-family: var(--f-titre); font-size: 17px; font-weight: 700; letter-spacing: -0.02em; }
  .p-nav :global(.p-nav-fermer) { display: none; }
  .p-onglets { display: flex; flex-direction: column; gap: 2px; }
  .p-onglets :global(.p-onglet) { display: flex; align-items: center; gap: 10px; width: 100%; min-height: max(36px, var(--cible)); padding: 6px 10px; border: 0; border-radius: var(--r-s); background: none; color: var(--gris); font: inherit; font-size: 14.5px; text-align: left; cursor: pointer; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .p-onglets :global(.p-onglet:hover) { color: var(--encre); background: color-mix(in srgb, var(--surface) 55%, transparent); }
  .p-onglets :global(.p-onglet.on) { background: var(--surface); color: var(--encre); box-shadow: var(--o1); font-weight: 600; }
  .p-onglets :global(.p-onglet:focus-visible) { outline: none; box-shadow: var(--anneau); }
  .p-onglets :global(.p-onglet svg) { flex: none; }
  .p-onglets :global(.p-onglet-txt) { display: flex; flex: 1; flex-direction: column; min-width: 0; }
  .p-onglets :global(.p-onglet-detail) { font-size: 12px; font-weight: 400; color: var(--gris); }
  .p-onglet-suite { display: none; color: var(--gris); }
  .p-pied { display: flex; flex-direction: column; gap: 4px; margin-top: auto; padding: 10px; }

  .p-page { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .p-top { flex: none; display: flex; align-items: center; gap: 10px; min-height: 60px; padding: env(safe-area-inset-top) 16px 0 24px; border-bottom: 1px solid var(--trait); }
  .p-titre { flex: 1; min-width: 0; margin: 0; font-family: var(--f-titre); font-size: 18px; }
  .p-note { flex: none; }
  .p-top :global(.p-retour) { display: none; }
  .p-corps { flex: 1; min-height: 0; overflow-x: hidden; overflow-y: auto; display: flex; flex-direction: column; gap: 28px; padding: 28px 40px 48px; }
  .p-corps.plein { overflow: hidden; gap: 0; padding: 0; }
  .p-barre { flex: none; display: flex; flex-direction: column; padding: 8px 16px calc(8px + var(--bas, env(safe-area-inset-bottom))); }

  @media (max-width: 700px) {
    .v-reglages { grid-template-columns: minmax(0, 1fr); }
    .v-reglages[data-view='list'] .p-page, .v-reglages[data-view='page'] .p-nav { display: none; }
    .p-nav { padding-bottom: calc(12px + var(--bas, env(safe-area-inset-bottom))); box-shadow: none; }
    .p-nav :global(.p-nav-fermer) { display: inline-grid; }
    .p-onglets :global(.p-onglet) { min-height: 48px; }
    .p-onglet-suite { display: inline-flex; }
    .p-top { gap: 6px; padding-inline: 4px 12px; }
    .p-top :global(.p-retour) { display: inline-flex; flex: none; gap: 6px; min-width: max(32px, var(--cible)); }
    .p-note { display: none; }
    .p-corps { padding: 20px 16px calc(32px + var(--bas, env(safe-area-inset-bottom))); gap: 24px; }
    .p-corps.plein { padding: 0; }
  }
  @media (max-width: 480px) {
    .p-top .p-court { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  }
</style>
