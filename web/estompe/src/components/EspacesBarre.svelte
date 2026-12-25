<script lang="ts">
  import Accessoire from './evenements/Accessoire.svelte'
  import { Icon } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { router, hrefs } from '../lib/route.svelte'
  import { openSearch } from '../lib/search.svelte'
  import { badge } from '../lib/format'
  import { nomService, servicesNav } from '../lib/servicesnav'

  const route = $derived(router.current)
  const services = $derived(servicesNav(route).filter((s) => s.id !== 'estompe'))
  const messagerie = $derived(!services.some((s) => s.actif))
  const mentions = $derived(app.mentions.length)

  let liste: HTMLElement
  let avant = $state(false)
  let apres = $state(false)

  function mesurer() {
    avant = liste.scrollLeft > 1
    apres = liste.scrollLeft + liste.clientWidth < liste.scrollWidth - 1
  }

  const montrerActif = () => liste.querySelector('[aria-current="page"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const glisser = (sens: 1 | -1) => liste.scrollBy({ left: sens * liste.clientWidth * 0.7 })

  function molette(e: WheelEvent) {
    if (e.ctrlKey || e.deltaX || !(avant || apres)) return
    e.preventDefault()
    liste.scrollBy({ left: e.deltaY, behavior: 'instant' })
  }

  $effect(() => {
    route
    montrerActif()
  })

  $effect(() => {
    services
    mesurer()
    if (typeof ResizeObserver === 'undefined') return
    const o = new ResizeObserver((entrees) => {
      if (entrees.some((e) => e.target === liste)) montrerActif()
      mesurer()
    })
    for (const el of [liste, ...liste.children]) o.observe(el)
    return () => o.disconnect()
  })
</script>

<header class="espaces-barre">
  <span class="espaces-logo" aria-hidden="true"><Icon name="plbls" size={26} /><Accessoire /></span>
  <div class="espaces-defile">
    <nav class="espaces-liste" aria-label="Espaces" bind:this={liste} onscroll={mesurer} onwheel={molette}>
      <a class="espace" class:active={messagerie} href={hrefs.home()} aria-current={messagerie ? 'page' : undefined}>
        <span class="app-pastille"><Icon name="estompe" size={22} /></span><span>Estompe</span>
        {#if mentions && !messagerie}<span class="pip" aria-label="{mentions} mentions">{mentions}</span>{/if}
      </a>
      {#each services as s (s.id)}
        <a class="espace" class:active={s.actif} href={s.href} title={s.titre} aria-label={nomService(s)} aria-current={s.actif ? 'page' : undefined}>
          <span class="app-pastille"><Icon name={s.icon} size={22} /></span><span>{s.label}</span>
          {#if s.nombre}<span class="pip" aria-hidden="true">{badge(s.nombre)}</span>{:else if s.pastille}<span class="sab-pip espaces-point"></span>{/if}
        </a>
      {/each}
    </nav>
    {#if avant}<button type="button" class="espaces-fleche avant" tabindex="-1" aria-label="Espaces précédents" title="Espaces précédents" onclick={() => glisser(-1)}><Icon name="droite" size={16} /></button>{/if}
    {#if apres}<button type="button" class="espaces-fleche apres" tabindex="-1" aria-label="Espaces suivants" title="Espaces suivants" onclick={() => glisser(1)}><Icon name="droite" size={16} /></button>{/if}
  </div>
  <button class="espaces-cherche" onclick={openSearch} aria-label="Recherche globale" title="Rechercher (Ctrl+K)"><Icon name="cherche" size={16} /><span class="grow">Rechercher</span><kbd>Ctrl K</kbd></button>
</header>

<style>
  .espaces-barre { --doux: color-mix(in srgb, var(--dock-texte) 68%, var(--dock-fond)); grid-column: 1 / -1; display: flex; align-items: center; gap: var(--espace-2); min-width: 0; height: 52px; padding: 0 12px 0 14px; box-sizing: border-box; background: var(--dock-fond); color: var(--dock-texte); }
  .espaces-logo { position: relative; display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); font-family: var(--f-titre); font-weight: 800; font-size: 17px; line-height: 1; }
  .espaces-logo { --logo-corps: #3a3550; background: #f6c6d6; }
  .espaces-defile { position: relative; flex: 1; min-width: 0; display: flex; }
  .espaces-liste { flex: 1; min-width: 0; display: flex; gap: 2px; overflow-x: auto; scrollbar-width: none; scroll-behavior: smooth; scroll-padding-inline: 40px; }
  .espaces-fleche { position: absolute; inset-block: 0; display: grid; align-items: center; width: 40px; padding: 0 4px; border: 0; color: var(--dock-texte); cursor: pointer; }
  .espaces-fleche.avant { left: 0; justify-items: start; background: linear-gradient(to left, transparent, var(--dock-fond) 40%); }
  .espaces-fleche.avant :global(svg) { transform: scaleX(-1); }
  .espaces-fleche.apres { right: 0; justify-items: end; background: linear-gradient(to right, transparent, var(--dock-fond) 40%); }
  .espaces-fleche:hover { color: var(--rose-fonce); }
  .espace { position: relative; flex: none; display: flex; align-items: center; gap: 7px; height: 36px; padding: 0 11px; border-radius: var(--r-s); color: var(--doux); font-size: 14px; text-decoration: none; white-space: nowrap; transition: background var(--d) var(--sortie), color var(--d) var(--sortie); }
  .espace:hover { background: color-mix(in srgb, var(--dock-texte) 9%, transparent); color: var(--dock-texte); }
  .espace:focus-visible, .espaces-cherche:focus-visible { outline: 2px solid var(--rose-fonce); outline-offset: -2px; }
  .espace.active { background: var(--rose); color: var(--encre); font-weight: 600; }
  .app-pastille { --logo-corps: #3a3550; display: grid; place-items: center; flex: none; width: 26px; height: 26px; margin-left: -4px; border-radius: 7px; background: #fde8ef; color: #3a3550; }
  .espace.active .app-pastille { background: #fff; }
  .espace .pip { background: var(--rose-fonce); color: var(--sur-rose-fonce); }
  .espaces-point { position: absolute; top: 6px; right: 4px; width: 8px; height: 8px; border-radius: 50%; background: var(--rose-fonce); }
  .espaces-cherche { display: flex; align-items: center; gap: 8px; flex: none; width: 220px; height: 34px; padding: 0 10px; border: 0; border-radius: var(--r-s); background: color-mix(in srgb, var(--dock-texte) 9%, transparent); color: var(--doux); font: inherit; font-size: 13.5px; text-align: left; cursor: pointer; }
  .espaces-cherche kbd { font-family: var(--f-mono); font-size: var(--t-min); background: transparent; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--dock-texte) 30%, transparent); }
  @media (prefers-reduced-motion: reduce) { .espaces-liste { scroll-behavior: auto; } }
  :global(html[data-motion='reduit']) .espaces-liste { scroll-behavior: auto; }
  @media (max-width: 900px) {
    .espaces-barre { padding: env(safe-area-inset-top) 6px 0 10px; height: calc(48px + env(safe-area-inset-top)); }
    .espaces-logo { width: 28px; height: 28px; font-size: 15px; }
    .espaces-cherche { display: none; }
    .espace { height: 40px; }
  }
</style>
