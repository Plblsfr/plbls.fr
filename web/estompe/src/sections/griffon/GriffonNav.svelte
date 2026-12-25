<script lang="ts">
  import { Bouton, Icon } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { dossierActif, menuDossier, nouveauDossier, panneau } from './gestes.svelte'
  import GriffonArbre from './GriffonArbre.svelte'
  import { griffon } from './griffon.svelte'
  import { hrefTag, LIENS, lienActif, vueDe } from './vues'

  let { integre = false }: { integre?: boolean } = $props()

  const route = $derived(router.page)
  const vue = $derived(route.name === 'griffon' ? vueDe(route.section, route.id) : 'accueil')
  const actif = $derived(lienActif(vue))
  const dossier = $derived(dossierActif())
  const tag = $derived(route.name === 'griffon' && vue === 'tag' ? route.id : null)

  $effect(() => {
    const d = dossier
    if (!d) return
    const parents = griffon.chemin(d).filter((c) => c.id !== d)
    untrack(() => { panneau.ouverts = { ...panneau.ouverts, ...Object.fromEntries(parents.map((c) => [c.id, true])) } })
  })
</script>

{#if !integre}<div class="side-head"><h2>Griffon</h2></div>{/if}
<div class="side-list">
  <nav class="grf-liens" aria-label="Griffon">
    {#each LIENS as l (l.id)}
      {@const ici = actif === l.id && !(l.id === 'notes' && dossier)}
      <a class="nav-item" class:active={ici} href={l.href} aria-current={ici ? 'page' : undefined}>
        <Icon name={l.id === 'notes' ? 'maison' : l.id === 'partages' ? 'gens' : 'corbeille'} size={18} />
        <span class="grow v-ell">{l.label}</span>
      </a>
    {/each}
  </nav>
  {#if app.griffon && griffon.lu}
    <nav class="grf-liens" aria-label="Dossiers et mots-clés">
      <div class="side-title grf-titre-dossiers"><span>Dossiers</span><Bouton variante="discret" compact icone="plus" aria-label="Nouveau dossier" onclick={() => void nouveauDossier(null)}>Nouveau</Bouton></div>
      <GriffonArbre parent={null} actif={dossier} ouverts={panneau.ouverts} menu={menuDossier} />
      {#if vue !== 'partages' && griffon.partagesRecus.dossiers.length}
        <p class="side-title">Partagés avec moi</p>
        <GriffonArbre parent={null} racines={griffon.partagesRecus.dossiers} actif={dossier} ouverts={panneau.ouverts} menu={menuDossier} />
      {/if}
      {#if griffon.tags.length}
        <p class="side-title">Mots-clés</p>
        <div class="grf-tags">
          {#each griffon.tags as t (t.tag)}<a class="grf-tag" class:active={tag === t.tag} href={hrefTag(t.tag)}>#{t.tag}<small>{t.nombre}</small></a>{/each}
        </div>
      {/if}
    </nav>
  {/if}
</div>
