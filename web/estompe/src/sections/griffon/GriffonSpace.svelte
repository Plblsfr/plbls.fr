<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { confirmer, saisir } from '../../lib/confirm.svelte'
  import { menuFrom, type MenuItem } from '../../lib/ctxmenu.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import type { Dossier, Note, Resultat } from './api'
  import GriffonArbre from './GriffonArbre.svelte'
  import GriffonDeplacer from './GriffonDeplacer.svelte'
  import GriffonListe, { type Ligne } from './GriffonListe.svelte'
  import GriffonNote from './GriffonNote.svelte'
  import GriffonPartage from './GriffonPartage.svelte'
  import { griffon } from './griffon.svelte'
  import { hrefDossier, hrefNote, hrefRecherche, hrefTag, LIENS, lienActif, requeteDe, vueDe } from './vues'

  let { section, id, requete, onmenu }: { section?: string; id?: string; requete?: string; onmenu: () => void } = $props()

  const vue = $derived(vueDe(section, id))
  const filtre = $derived(requeteDe(requete))
  const dossierActif = $derived(vue === 'dossier' ? (id ?? null) : vue === 'note' && id ? (griffon.notes[id]?.folder_id ?? null) : null)

  let arbre = $state(false)
  let ouverts = $state<Record<string, boolean>>({})
  let fenetre = $state<{ type: 'deplacer' | 'partager'; genre: 'note' | 'folder'; id: string } | null>(null)
  let recherche = $state('')
  let resultats = $state<Ligne[] | null>(null)
  let rechercheLocale = $state(false)
  let erreurRecherche = $state('')

  $effect(() => {
    const d = dossierActif
    if (!d) return
    untrack(() => {
      const suivant = { ...ouverts }
      for (const c of griffon.chemin(d)) if (c.id !== d) suivant[c.id] = true
      ouverts = suivant
    })
  })

  $effect(() => {
    const ici = vue
    untrack(() => { arbre = false; if (ici !== 'recherche') recherche = '' })
  })

  $effect(() => {
    if (vue !== 'recherche') return
    const { q, tag } = filtre
    untrack(() => {
      recherche = q
      resultats = null
      erreurRecherche = ''
      void griffon.chercher(q, tag || undefined).then((r) => {
        if (requeteDe(requete).q !== q) return
        rechercheLocale = r.local
        resultats = r.resultats.map((x: Resultat) => ({ note: griffon.notes[x.id], extrait: x.snippet })).filter((l) => !!l.note)
      }).catch((e) => { erreurRecherche = e instanceof Error ? e.message : 'La recherche a échoué.' })
    })
  })

  $effect(() => {
    const c = griffon.conflits[0]
    if (!c) return
    untrack(() => {
      notify.info(`« ${c.titre || 'Sans titre'} » a été modifiée ailleurs : ta version est enregistrée dans une copie.`)
      if (vue === 'note' && id === c.de) router.go(hrefNote(c.vers))
      griffon.oublierConflit(c.de)
    })
  })

  $effect(() => {
    if (vue !== 'lien' || !id || !griffon.charge) return
    const n = griffon.parTitre(id)
    untrack(() => { if (n) router.go(hrefNote(n.id)) })
  })

  $effect(() => {
    if (vue !== 'note' || !id || !griffon.charge) return
    if (!griffon.notes[id]) untrack(() => router.go(hrefs.griffon()))
  })

  $effect(() => {
    if (vue !== 'dossier' || !id || !griffon.charge) return
    const d = griffon.dossiers[id]
    if (!d || d.deleted_at) untrack(() => router.go(hrefs.griffon()))
  })

  $effect(() => {
    if (vue === 'partages') untrack(() => { void griffon.chargerPartages() })
  })

  onMount(() => {
    const sub = app.griffonMe?.sub
    if (sub) void griffon.ouvrir(sub)
    griffon.demarrerBoucle()
    const enLigne = () => void griffon.synchroniser()
    const visibilite = () => {
      if (document.visibilityState === 'visible') void griffon.synchroniser()
      else void griffon.sauvegarderMaintenant()
    }
    window.addEventListener('online', enLigne)
    document.addEventListener('visibilitychange', visibilite)
    window.addEventListener('pagehide', visibilite)
    return () => {
      griffon.arreterBoucle()
      void griffon.sauvegarderMaintenant()
      window.removeEventListener('online', enLigne)
      document.removeEventListener('visibilitychange', visibilite)
      window.removeEventListener('pagehide', visibilite)
    }
  })

  function nouvelleNote(dossier: string | null = dossierActif, titre = '') {
    const d = dossier && griffon.dossiers[dossier]?.role !== 'read' ? dossier : null
    router.go(hrefNote(griffon.creerNote(d, titre)))
  }

  async function nouveauDossier(parent: string | null) {
    const nom = await saisir({ titre: parent ? 'Nouveau sous-dossier' : 'Nouveau dossier', action: 'Créer', saisie: { label: 'Nom du dossier' } })
    if (!nom?.trim()) return
    const d = griffon.creerDossier(parent, nom.trim().slice(0, 200))
    if (parent) ouverts = { ...ouverts, [parent]: true }
    router.go(hrefDossier(d))
  }

  async function renommer(d: Dossier) {
    const nom = await saisir({ titre: 'Renommer le dossier', action: 'Renommer', saisie: { label: 'Nom du dossier', valeur: d.name } })
    if (nom?.trim()) griffon.renommerDossier(d.id, nom.trim().slice(0, 200))
  }

  async function supprimerDossier(d: Dossier) {
    const ok = await confirmer({ titre: `Mettre « ${d.name} » à la corbeille ?`, message: 'Ses sous-dossiers et ses notes partent avec lui. Tu peux tout restaurer depuis la corbeille.', action: 'Mettre à la corbeille', destructif: true })
    if (!ok) return
    const retour = d.parent_id && griffon.dossiers[d.parent_id] ? hrefDossier(d.parent_id) : hrefs.griffon()
    griffon.supprimerDossier(d.id)
    if (vue === 'dossier' && griffon.descendants(d.id).has(id ?? '')) router.go(retour)
  }

  function menuDossier(d: Dossier): MenuItem[] {
    if (d.deleted_at) return d.role === 'owner' ? [{ label: 'Restaurer', run: () => griffon.restaurerDossier(d.id) }] : []
    const items: MenuItem[] = []
    if (d.role !== 'read') {
      items.push({ label: 'Nouvelle note ici', run: () => nouvelleNote(d.id) }, { label: 'Nouveau sous-dossier', run: () => void nouveauDossier(d.id) })
      items.push({ label: 'Renommer…', sep: true, run: () => void renommer(d) }, { label: 'Déplacer…', run: () => (fenetre = { type: 'deplacer', genre: 'folder', id: d.id }) })
    }
    if (d.role === 'owner') items.push({ label: 'Partager…', run: () => (fenetre = { type: 'partager', genre: 'folder', id: d.id }) })
    if (d.role !== 'read') items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void supprimerDossier(d) })
    return items
  }

  function menuNote(n: Note): MenuItem[] {
    if (n.deleted_at) return n.role === 'owner' ? [{ label: 'Restaurer', run: () => griffon.restaurerNote(n.id) }] : []
    const items: MenuItem[] = [{ label: 'Ouvrir', run: () => router.go(hrefNote(n.id)) }]
    if (n.role !== 'read') items.push({ label: 'Déplacer…', run: () => (fenetre = { type: 'deplacer', genre: 'note', id: n.id }) })
    if (n.role === 'owner') items.push({ label: 'Partager…', run: () => (fenetre = { type: 'partager', genre: 'note', id: n.id }) })
    if (n.role !== 'read') items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => griffon.supprimerNote(n.id) })
    return items
  }

  async function viderCorbeille() {
    const ok = await confirmer({ titre: 'Vider la corbeille ?', message: 'Les notes, dossiers et fichiers joints de ta corbeille seront effacés définitivement.', action: 'Vider', destructif: true })
    if (!ok) return
    if (await griffon.viderCorbeille()) notify.ok('Corbeille vidée.')
    else notify.fail(griffon.erreur || 'La corbeille n’a pas pu être vidée.')
  }

  function chercher(e: SubmitEvent) {
    e.preventDefault()
    const q = recherche.trim()
    if (q) router.go(hrefRecherche(q))
  }

  const lignes = (notes: Note[]): Ligne[] => notes.map((note) => ({ note }))
  const dossier = $derived(vue === 'dossier' && id ? griffon.dossiers[id] : undefined)
  const notesTag = $derived(vue === 'tag' && id ? griffon.liste.filter((n) => !n.deleted_at && n.tags.includes(id.toLowerCase())).sort((a, b) => b.updated_at.localeCompare(a.updated_at)) : [])
  const actif = $derived(lienActif(vue))
  const statut = $derived(griffon.reseau === 'hors-ligne' ? { texte: griffon.enAttente ? `Hors ligne · ${griffon.enAttente} en attente` : 'Hors ligne', classe: 'grf-statut--hors' } : griffon.enAttente || griffon.synchronisation ? { texte: 'Enregistrement…', classe: '' } : { texte: 'Enregistré', classe: 'grf-statut--ok' })
</script>

{#snippet restaurer(x: Note | Dossier)}
  {#if x.role === 'owner'}
    <button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => ('name' in x ? griffon.restaurerDossier(x.id) : griffon.restaurerNote(x.id))}><Icon name="retablis" size={14} />Restaurer</button>
  {/if}
{/snippet}

<div class="grf" data-vue={vue} data-arbre={arbre ? 'ouvert' : 'ferme'}>
  <aside class="grf-cote" aria-label="Dossiers de Griffon">
    <div class="grf-cote-tete">
      <button class="plbls-button grow" onclick={() => nouvelleNote()}><Icon name="plus" size={16} />Nouvelle note</button>
      <button class="ib" aria-label="Nouveau dossier" title="Nouveau dossier" onclick={() => void nouveauDossier(null)}><Icon name="dossier" size={18} /></button>
    </div>
    <nav class="side-list grf-cote-liste" aria-label="Griffon">
      {#each LIENS as l (l.id)}
        <a class="nav-item" class:active={actif === l.id && vue !== 'dossier' && vue !== 'note' && vue !== 'tag'} href={l.href} aria-current={actif === l.id ? 'page' : undefined}>
          <Icon name={l.id === 'notes' ? 'maison' : l.id === 'partages' ? 'gens' : 'corbeille'} size={16} /><span class="grow truncate">{l.label}</span>
        </a>
      {/each}
      <p class="grf-cote-titre">Dossiers</p>
      <GriffonArbre parent={null} actif={dossierActif} {ouverts} menu={menuDossier} />
      {#if !griffon.sousDossiers(null).length}<p class="grf-cote-vide">Aucun dossier.</p>{/if}
      {#if griffon.partagesRecus.dossiers.length}
        <p class="grf-cote-titre">Partagés avec moi</p>
        <GriffonArbre parent={null} racines={griffon.partagesRecus.dossiers} actif={dossierActif} {ouverts} menu={menuDossier} />
      {/if}
      {#if griffon.tags.length}
        <p class="grf-cote-titre">Tags</p>
        <div class="grf-tags">
          {#each griffon.tags as t (t.tag)}<a class="grf-tag" class:active={vue === 'tag' && id === t.tag} href={hrefTag(t.tag)}>#{t.tag}<small>{t.nombre}</small></a>{/each}
        </div>
      {/if}
    </nav>
  </aside>
  <button class="grf-voile" aria-label="Fermer les dossiers" tabindex={arbre ? 0 : -1} onclick={() => (arbre = false)}></button>

  <div class="grf-principal">
    <header class="grf-barre">
      <button class="ib burger" onclick={onmenu} aria-label="Menu"><Icon name="menu" /></button>
      <button class="ib grf-arbre-bouton" aria-label="Dossiers" aria-expanded={arbre} onclick={() => (arbre = !arbre)}><Icon name="dossier" size={18} /></button>
      <form class="grf-recherche" role="search" onsubmit={chercher}>
        <Icon name="cherche" size={16} />
        <input type="search" placeholder="Rechercher dans les notes" aria-label="Rechercher dans les notes" bind:value={recherche} />
      </form>
      <span class="grf-statut {statut.classe}" role="status" title={griffon.erreur || undefined}>{statut.texte}</span>
    </header>

    <div class="grf-defile">
      {#if !griffon.charge}
        {#if griffon.erreur}
          <section class="grf-etat" role="alert">
            <h2>Griffon ne répond pas</h2>
            <p>{griffon.erreur}</p>
            <button class="plbls-button" onclick={() => void griffon.synchroniser()}><Icon name="actualise" size={16} />Réessayer</button>
          </section>
        {:else}<div class="grf-etat"><Loader text="Chargement des notes…" /></div>{/if}
      {:else if vue === 'note' && id && griffon.notes[id]}
        {#key id}
          <GriffonNote {id} ondeplacer={() => (fenetre = { type: 'deplacer', genre: 'note', id })} onpartager={() => (fenetre = { type: 'partager', genre: 'note', id })} />
        {/key}
      {:else if vue === 'dossier' && dossier}
        <section class="grf-page">
          <header class="grf-page-tete">
            <nav class="grf-fil" aria-label="Emplacement">
              {#if dossier.role === 'owner'}<a href={hrefs.griffon()}>Mes notes</a>{:else}<a href={hrefs.griffon('partages')}>Partagées</a>{/if}
              {#each griffon.chemin(dossier.parent_id) as c (c.id)}<span aria-hidden="true">/</span><a href={hrefDossier(c.id)}>{c.name}</a>{/each}
            </nav>
            <div class="grf-page-titre">
              <h1 class="truncate">{dossier.name}</h1>
              {#if dossier.role === 'read'}<span class="grf-puce">Lecture seule</span>{/if}
              {#if dossier.role !== 'read'}<button class="plbls-button plbls-button--compact" onclick={() => nouvelleNote(dossier.id)}><Icon name="plus" size={14} />Note</button>{/if}
              {#if menuDossier(dossier).length}<button class="ib" aria-haspopup="menu" aria-label="Options du dossier" onclick={(e) => menuFrom(e.currentTarget, menuDossier(dossier))}><Icon name="more" size={18} /></button>{/if}
            </div>
          </header>
          <GriffonListe dossiers={griffon.sousDossiers(dossier.id)} notes={lignes(griffon.notesDe(dossier.id))} vide="Ce dossier est vide." {menuDossier} {menuNote} />
        </section>
      {:else if vue === 'tag' && id}
        <section class="grf-page">
          <header class="grf-page-tete"><div class="grf-page-titre"><h1>#{id}</h1><span class="v-note">{notesTag.length} note{notesTag.length > 1 ? 's' : ''}</span></div></header>
          <GriffonListe notes={lignes(notesTag)} vide="Aucune note ne porte ce tag." {menuNote} />
        </section>
      {:else if vue === 'recherche'}
        <section class="grf-page">
          <header class="grf-page-tete"><div class="grf-page-titre"><h1>Recherche</h1>{#if filtre.q}<span class="v-note truncate">« {filtre.q} »</span>{/if}</div></header>
          {#if rechercheLocale}<p class="v-note">Hors ligne : recherche dans les notes de cet appareil.</p>{/if}
          {#if erreurRecherche}<div class="plbls-alert plbls-alert--erreur" role="alert"><p class="plbls-alert__corps">{erreurRecherche}</p></div>
          {:else if !filtre.q}<p class="grf-vide">Tape un mot dans la barre de recherche.</p>
          {:else if !resultats}<Loader />
          {:else}<GriffonListe notes={resultats} vide="Aucune note ne correspond." {menuNote} />{/if}
        </section>
      {:else if vue === 'partages'}
        <section class="grf-page">
          <header class="grf-page-tete"><div class="grf-page-titre"><h1>Partagées avec moi</h1></div></header>
          <GriffonListe dossiers={griffon.partagesRecus.dossiers} notes={lignes(griffon.partagesRecus.notes)} vide="Personne ne t’a encore partagé de note." {menuDossier} {menuNote} />
          {#if griffon.partages?.given.length}
            <h2 class="grf-sous-titre">Ce que je partage</h2>
            <ul class="grf-liste">
              {#each griffon.partages.given as p (p.id)}
                {@const cible = p.kind === 'note' ? griffon.notes[p.target_id] : griffon.dossiers[p.target_id]}
                {#if cible}
                  <li class="grf-item">
                    <a class="grf-item-lien" href={p.kind === 'note' ? hrefNote(p.target_id) : hrefDossier(p.target_id)}>
                      <span class="grf-item-ico" aria-hidden="true"><Icon name={p.kind === 'note' ? 'file' : 'dossier'} size={18} /></span>
                      <span class="grf-item-corps"><strong class="truncate">{'name' in cible ? cible.name : cible.title || 'Sans titre'}</strong><small>{p.email} · {p.role === 'write' ? 'écriture' : 'lecture'}</small></span>
                    </a>
                    <button class="ib" aria-label="Gérer le partage" onclick={() => (fenetre = { type: 'partager', genre: p.kind, id: p.target_id })}><Icon name="reglages" size={16} /></button>
                  </li>
                {/if}
              {/each}
            </ul>
          {/if}
          {#if griffon.erreurPartages}<p class="v-note">{griffon.erreurPartages}</p>{/if}
        </section>
      {:else if vue === 'corbeille'}
        <section class="grf-page">
          <header class="grf-page-tete">
            <div class="grf-page-titre">
              <h1>Corbeille</h1>
              {#if griffon.corbeille.notes.length || griffon.corbeille.dossiers.length}<button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void viderCorbeille()}><Icon name="corbeille" size={14} />Vider</button>{/if}
            </div>
            <p class="v-note">Les éléments supprimés y restent quelques semaines avant d’être effacés.</p>
          </header>
          <GriffonListe dossiers={griffon.corbeille.dossiers} notes={lignes(griffon.corbeille.notes)} vide="La corbeille est vide." {menuDossier} {menuNote} action={restaurer} />
        </section>
      {:else if vue === 'lien' && id}
        <section class="grf-etat">
          <h2>Aucune note « {id} »</h2>
          <p>Ce lien pointe vers une note qui n’existe pas encore.</p>
          <button class="plbls-button" onclick={() => nouvelleNote(null, id.slice(0, 300))}><Icon name="plus" size={16} />Créer « {id} »</button>
        </section>
      {:else}
        <section class="grf-page">
          <header class="grf-page-tete">
            <div class="grf-page-titre"><h1>Mes notes</h1></div>
          </header>
          {#if !griffon.liste.length && !Object.keys(griffon.dossiers).length}
            <div class="grf-etat">
              <span class="grf-rond"><Icon name="griffon" size={26} /></span>
              <h2>Ta première note</h2>
              <p>Écris en Markdown enrichi : tâches, encadrés, liens entre notes avec [[titre]], images et aperçus de liens. Tout reste lisible hors ligne.</p>
              <button class="plbls-button" onclick={() => nouvelleNote(null)}><Icon name="plus" size={16} />Nouvelle note</button>
            </div>
          {:else}
            <GriffonListe dossiers={griffon.sousDossiers(null)} notes={lignes(griffon.notesDe(null))} vide="Aucune note à la racine." {menuDossier} {menuNote} />
            {#if griffon.recentes.length}
              <h2 class="grf-sous-titre">Récentes</h2>
              <GriffonListe notes={lignes(griffon.recentes.slice(0, 10))} {menuNote} />
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  </div>
</div>

{#if fenetre?.type === 'deplacer'}
  <GriffonDeplacer genre={fenetre.genre} id={fenetre.id} onclose={() => (fenetre = null)} />
{:else if fenetre?.type === 'partager'}
  <GriffonPartage genre={fenetre.genre} id={fenetre.id} onclose={() => (fenetre = null)} />
{/if}
