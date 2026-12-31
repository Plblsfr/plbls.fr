<script lang="ts">
  import { BoutonIcone, EntetePage, fermableParRetour, Icon, menuFrom, pluriel, Segments } from '@plbls/ui-svelte'
  import ServiceNav from '$socle/components/ServiceNav.svelte'
  import { complement } from '$socle/lib/entete.svelte'
  import { garderPlace } from '$socle/lib/place.svelte'
  import Avatar from './components/Avatar.svelte'
  import Logo from './components/Logo.svelte'
  import Rechercher from './components/Rechercher.svelte'
  import { dansLAppli } from './lib/appli'
  import { aTraiter } from './lib/atraiter.svelte'
  import { MENU, ongletDe, pageDe, PANNEAUX } from './lib/menu'
  import { seDeconnecter } from './lib/porte'
  import { hrefs, lieu, router } from './lib/route.svelte'
  import type { Moi } from './lib/store.svelte'
  import { theme } from './lib/theme.svelte'
  import { surveiller, verrouiller } from './lib/verrou'
  import Page from './Page.svelte'

  let { moi }: { moi: Moi } = $props()
  let menu = $state(false)
  let cherche = $state(false)
  const ici = $derived(lieu())
  const page = $derived(pageDe(ici.page))
  const onglet = $derived(ongletDe(page, ici.onglet))
  const dedans = $derived(ici.page === 'personnes' && ici.onglet)
  const comptes = $derived<Record<string, number>>({ accueil: aTraiter.attentes.total, retours: aTraiter.attentes.reports.length, personnes: aTraiter.attentes.access.length, securite: aTraiter.attentes.alerts.length, machines: aTraiter.attentes.monitors.length })
  const A = localStorage.getItem('variante') !== 'b'
  const rubrique = $derived(PANNEAUX.find((r) => r.liens.some((l) => l.page === page.id)) ?? PANNEAUX[0])
  const compteRubrique = (r: (typeof PANNEAUX)[number]) => [...new Set(r.liens.map((l) => l.page))].reduce((n, p) => n + (comptes[p] ?? 0), 0)
  const liens = $derived(rubrique.liens.map((l) => ({ href: hrefs.page(l.page, l.onglet), label: l.nom, groupe: l.groupe, actif: l.page === page.id && (l.onglet ?? '') === (page.onglets ? onglet : ''), compte: l.compte ? comptes[l.page] : 0, alerte: true })))
  const titre = $derived(complement.partie.titre ?? (A ? liens.find((l) => l.actif)?.label : undefined) ?? page.nom)
  let compte = $state<HTMLElement>()
  const ouvrirCompte = () => menuFrom(compte!, [
    { label: theme.sombre ? 'Passer au clair' : 'Passer au sombre', icone: theme.sombre ? 'soleil' : 'lune', run: () => theme.basculer() },
    { label: 'Ouvrir Plbls', icone: 'plbls', run: () => location.assign(moi.plbls) },
    { label: 'Se déconnecter', icone: 'sortie', sep: true, run: () => seDeconnecter(moi.gateway, dansLAppli() ? location.origin : moi.plbls) },
  ], true)

  $effect(() => aTraiter.suivre())
  $effect(() => surveiller(moi.lock_minutes, verrouiller))
  $effect(() => { if (menu) return fermableParRetour(() => (menu = false)) })
  $effect(() => { document.title = `${titre} · Tanière` })
  function touche(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); cherche = true }
    else if (e.key === 'Escape' && menu) menu = false
  }
</script>

<svelte:window onkeydown={touche} />
<a class="skip-link" href="#contenu" onclick={(e) => { e.preventDefault(); document.getElementById('contenu')?.focus() }}>Aller au contenu</a>
{#snippet lien(nom: string, icone: import('@plbls/ui-svelte').IconName, href: string, ici: boolean, n: number)}
  <a class="ad-lien" {href} aria-current={ici ? 'page' : undefined} onclick={() => (menu = A && href !== hrefs.accueil())}>
    <Icon name={icone} size={18} />{nom}{#if n}<b><span aria-hidden="true">{n}</span><span class="v-sr">{pluriel(n, 'chose')} à traiter</span></b>{/if}
  </a>
{/snippet}
<div class="ad" class:ouvert={menu} class:deux={A} class:seul={rubrique.liens.length < 2}>
  <div class="ad-tiroirs">
  <aside class="ad-cote">
    <a class="ad-marque" href={hrefs.accueil()} onclick={() => (menu = false)}><Logo taille={34} />Tanière</a>
    <button class="ad-chercher" onclick={() => { menu = false; cherche = true }}><Icon name="cherche" size={17} />Rechercher<kbd>Ctrl K</kbd></button>
    <nav class="ad-nav" aria-label="Pages">
      {#if A}
        {#each PANNEAUX as r (r.id)}{@render lien(r.nom, r.icone, r.id === 'accueil' ? hrefs.accueil() : hrefs.page(r.liens[0].page, r.liens[0].onglet), r === rubrique, r.id === 'accueil' ? 0 : compteRubrique(r))}{/each}
      {:else}
        {#each MENU as g (g.groupe)}
          {#if g.groupe}<h2>{g.groupe}</h2>{/if}
          {#each g.pages as p (p.id)}{@render lien(p.nom, p.icone, p.id === 'accueil' ? hrefs.accueil() : hrefs.page(p.id), p.id === page.id, p.id === 'accueil' ? 0 : (comptes[p.id] ?? 0))}{/each}
        {/each}
      {/if}
    </nav>
    <div class="ad-moi">
      <button class="ad-compte" bind:this={compte} onclick={ouvrirCompte} aria-haspopup="menu"><Avatar nom={moi.name} cle={moi.sub} /><span class="v-ell">{moi.name}</span></button>
      <BoutonIcone icone="cadenas" label="Verrouiller" onclick={verrouiller} />
    </div>
  </aside>
  {#if A && rubrique.liens.length > 1}<aside class="side" onclickcapture={(e) => { if ((e.target as Element).closest('a')) menu = false }} role="presentation"><ServiceNav service={{ titre: rubrique.nom, icon: rubrique.icone, liens }} /></aside>{/if}
  </div>
  <button class="ad-voile" aria-label="Fermer le menu" onclick={() => (menu = false)}></button>
  <div class="ad-main">
    <EntetePage {...complement.partie} {titre} onmenu={() => (menu = true)} nonLus={aTraiter.attentes.total} />
    {#if !A && page.onglets && !dedans}
      <div class="ad-onglets"><Segments mode="liens" apparence="onglets" label={page.nom} valeur={onglet} options={page.onglets.map(([id, nom]) => ({ valeur: id, label: nom, href: hrefs.page(page.id, id) }))} /></div>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <main class="ad-defile" id="contenu" tabindex="0" aria-label={titre} use:garderPlace>
      {#key `${page.id}/${onglet}/${dedans}`}<Page page={page.id} {onglet} {ici} />{/key}
    </main>
  </div>
</div>
{#if cherche}<Rechercher onclose={() => (cherche = false)} aller={(href) => { cherche = false; router.go(href) }} />{/if}
