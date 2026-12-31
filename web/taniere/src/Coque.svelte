<script lang="ts">
  import { BoutonIcone, EntetePage, fermableParRetour, Icon, menuFrom, pluriel, Segments } from '@plbls/ui-svelte'
  import { complement } from '$socle/lib/entete.svelte'
  import { garderPlace } from '$socle/lib/place.svelte'
  import Avatar from './components/Avatar.svelte'
  import Logo from './components/Logo.svelte'
  import Rechercher from './components/Rechercher.svelte'
  import { dansLAppli } from './lib/appli'
  import { aTraiter } from './lib/atraiter.svelte'
  import { familleDe, MENU, ongletDe, pageDe } from './lib/menu'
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
  const comptes = $derived<Record<string, number>>({ accueil: aTraiter.attentes.total, personnes: aTraiter.attentes.access.length + aTraiter.attentes.reports.length, securite: aTraiter.attentes.alerts.length, machines: aTraiter.attentes.monitors.length, medias: aTraiter.attentes.requests.length })
  const parOnglet = $derived<Record<string, number>>(page.id === 'personnes' ? { comptes: aTraiter.attentes.access.length, retours: aTraiter.attentes.reports.length } : page.id === 'medias' ? { demandes: aTraiter.attentes.requests.length } : {})
  const titre = $derived(complement.partie.titre ?? page.nom)
  let compte = $state<HTMLElement>()
  const ouvrirCompte = () => menuFrom(compte!, [
    { label: theme.sombre ? 'Passer au clair' : 'Passer au sombre', icone: theme.sombre ? 'soleil' : 'lune', run: () => theme.basculer() },
    { label: 'Ouvrir Plbls', icone: 'plbls', run: () => location.assign(moi.plbls) },
    { label: 'Se déconnecter', icone: 'sortie', sep: true, run: () => seDeconnecter(moi.gateway, dansLAppli() ? location.origin : moi.plbls) },
  ], true)

  $effect(() => aTraiter.suivre())
  $effect(() => surveiller(moi.lock_minutes, verrouiller))
  $effect(() => { if (menu) return fermableParRetour(() => (menu = false)) })
  $effect(() => { onglet; document.querySelector('.ad-onglets [aria-current]')?.scrollIntoView?.({ block: 'nearest', inline: 'center' }) })
  $effect(() => { document.title = `${titre} · Tanière` })
  function touche(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); cherche = true }
    else if (e.key === 'Escape' && menu) menu = false
  }
</script>

<svelte:window onkeydown={touche} />
<a class="skip-link" href="#contenu" onclick={(e) => { e.preventDefault(); document.getElementById('contenu')?.focus() }}>Aller au contenu</a>
<div class="ad" class:ouvert={menu}>
  <aside class="ad-cote">
    <a class="ad-marque" href={hrefs.accueil()} onclick={() => (menu = false)}><Logo taille={34} />Tanière</a>
    <button class="ad-chercher" onclick={() => { menu = false; cherche = true }}><Icon name="cherche" size={17} />Rechercher<kbd>Ctrl K</kbd></button>
    <nav class="ad-nav" aria-label="Pages">
      {#each MENU as g (g.groupe)}
        {#if g.groupe}<h2>{g.groupe}</h2>{/if}
        {#each g.pages as p (p.id)}
          <a class="ad-lien" href={p.id === 'accueil' ? hrefs.accueil() : hrefs.page(p.id)} aria-current={p.id === page.id ? 'page' : undefined} onclick={() => (menu = false)}>
            <Icon name={p.icone} size={18} />{p.nom}{#if comptes[p.id]}<b><span aria-hidden="true">{comptes[p.id]}</span><span class="v-sr">{pluriel(comptes[p.id], 'chose')} à traiter</span></b>{/if}
          </a>
        {/each}
      {/each}
    </nav>
    <div class="ad-moi">
      <button class="ad-compte" bind:this={compte} onclick={ouvrirCompte} aria-haspopup="menu"><Avatar nom={moi.name} cle={moi.sub} /><span class="v-ell">{moi.name}</span></button>
      <BoutonIcone icone="cadenas" label="Verrouiller" onclick={verrouiller} />
    </div>
  </aside>
  <button class="ad-voile" aria-label="Fermer le menu" onclick={() => (menu = false)}></button>
  <div class="ad-main">
    <EntetePage {...complement.partie} {titre} onmenu={() => (menu = true)} nonLus={aTraiter.attentes.total} />
    {#if page.onglets}
      <div class="ad-onglets"><Segments mode="liens" apparence="onglets" label={page.nom} valeur={familleDe(page, onglet)?.[0]} options={page.onglets.map(([id, nom]) => ({ valeur: id, label: nom, compte: parOnglet[id] || undefined, href: hrefs.page(page.id, id) }))} /></div>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <main class="ad-defile" id="contenu" tabindex="0" aria-label={titre} use:garderPlace>
      {#key `${page.id}/${onglet}`}<Page page={page.id} {onglet} {ici} />{/key}
    </main>
  </div>
</div>
{#if cherche}<Rechercher onclose={() => (cherche = false)} aller={(href) => { cherche = false; router.go(href) }} />{/if}
