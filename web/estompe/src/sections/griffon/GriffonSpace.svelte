<script lang="ts">
  import { Attente, Icon, confirmer, saisir, menuFrom, type MenuItem, BoutonIcone, Bouton, pluriel } from '@plbls/ui-svelte'
  import { flushSync, onMount, untrack } from 'svelte'
  import Entete from '../../components/Entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { DELAI_RECHERCHE, RechercheVive } from '../../lib/recherche.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { subConnu } from '../../lib/services'
  import { notify } from '../../lib/ui'
  import type { Dossier, Note, Resultat } from './api'
  import GriffonArbre from './GriffonArbre.svelte'
  import GriffonDeplacer from './GriffonDeplacer.svelte'
  import GriffonListe, { type Ligne } from './GriffonListe.svelte'
  import GriffonNote from './GriffonNote.svelte'
  import GriffonPartage from './GriffonPartage.svelte'
  import GriffonPersonnes from './GriffonPersonnes.svelte'
  import { apresJet, jeter, recuperer } from './gestes'
  import { griffon } from './griffon.svelte'
  import { hrefDossier, hrefNote, hrefRecherche, hrefTag, requeteDe, vueDe } from './vues'

  let { section, id, requete }: { section?: string; id?: string; requete?: string } = $props()

  const vue = $derived(vueDe(section, id))
  const filtre = $derived(requeteDe(requete))
  const dossierActif = $derived(vue === 'dossier' ? (id ?? null) : vue === 'note' && id ? (griffon.notes[id]?.folder_id ?? null) : null)

  let arbre = $state(false)
  $effect(() => { if (arbre) return fermableParRetour(() => (arbre = false)) })
  let ouverts = $state<Record<string, boolean>>({})
  let fenetre = $state<{ type: 'deplacer' | 'partager'; genre: 'note' | 'folder'; id: string } | null>(null)
  let recherche = $state('')
  let demandee = ''
  let rechercheLocale = $state(false)
  const vive = new RechercheVive<Resultat>(async (q) => {
    const r = await griffon.chercher(q, filtre.tag || undefined)
    rechercheLocale = r.local
    return r.resultats.filter((x) => griffon.notes[x.id])
  }, 0)
  const resultats = $derived<Ligne[] | null>(vive.resultats && vive.resultats.map((x) => ({ note: griffon.notes[x.id], extrait: x.snippet })).filter((l) => !!l.note))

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
    untrack(() => { arbre = false; if (ici !== 'recherche') { recherche = demandee = ''; vive.vider() } })
  })

  $effect(() => {
    if (vue !== 'recherche' || !griffon.lu) return
    const { q } = filtre
    untrack(() => {
      if (q !== demandee) recherche = demandee = q
      void vive.lancer(q)
    })
  })

  $effect(() => {
    const c = griffon.conflits[0]
    if (!c) return
    untrack(() => {
      notify.info(`« ${c.titre || 'Sans titre'} » a été modifiée ailleurs : ta version est enregistrée dans une copie.`)
      if (vue === 'note' && id === c.de) router.remplacer(hrefNote(c.vers))
      griffon.oublierConflit(c.de)
    })
  })

  $effect(() => {
    if (vue !== 'lien' || !id || !griffon.lu) return
    const n = griffon.parTitre(id)
    untrack(() => { if (n) router.remplacer(hrefNote(n.id)) })
  })

  async function rattraper(absent: () => boolean) {
    await griffon.synchroniser()
    if (absent()) router.remplacer(hrefs.griffon())
  }

  $effect(() => {
    if (vue !== 'note' || !id || !griffon.lu) return
    if (!griffon.notes[id]) untrack(() => void rattraper(() => vue === 'note' && !!id && !griffon.notes[id]))
  })

  $effect(() => {
    if (vue !== 'dossier' || !id || !griffon.lu) return
    const d = griffon.dossiers[id]
    if (!d || d.deleted_at) untrack(() => void rattraper(() => vue === 'dossier' && !!id && (!griffon.dossiers[id] || !!griffon.dossiers[id].deleted_at)))
  })

  $effect(() => {
    if (vue === 'partages' || griffon.charge) untrack(() => { void griffon.chargerPartages() })
  })

  const sub = $derived(app.griffonMe?.sub || subConnu())
  $effect(() => { if (sub) untrack(() => void griffon.ouvrir(sub)) })
  const relire = () => (sub ? griffon.synchroniser() : app.redemander())

  onMount(() => {
    griffon.demarrerBoucle()
    const revenu = () => { enLigne = true; void griffon.synchroniser() }
    const coupe = () => (enLigne = false)
    const visibilite = () => {
      if (document.visibilityState === 'visible') void griffon.synchroniser()
      else void griffon.sauvegarderMaintenant()
    }
    window.addEventListener('online', revenu)
    window.addEventListener('offline', coupe)
    document.addEventListener('visibilitychange', visibilite)
    window.addEventListener('pagehide', visibilite)
    return () => {
      griffon.arreterBoucle()
      void griffon.sauvegarderMaintenant()
      window.removeEventListener('online', revenu)
      window.removeEventListener('offline', coupe)
      document.removeEventListener('visibilitychange', visibilite)
      window.removeEventListener('pagehide', visibilite)
    }
  })

  function nouvelleNote(dossier: string | null = dossierActif, titre = '') {
    const d = dossier && griffon.dossiers[dossier]?.role !== 'read' ? dossier : null
    const href = hrefNote(griffon.creerNote(d, titre))
    router.go(href)
    flushSync()
    document.querySelector<HTMLElement>('.grf-note-titre')?.focus()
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
    const dedans = vue === 'dossier' && griffon.descendants(d.id).has(id ?? '')
    if (await jeter(d) && dedans) apresJet(d.parent_id)
  }

  function menuDossier(d: Dossier): MenuItem[] {
    if (d.deleted_at) return d.role === 'owner' ? [{ label: 'Restaurer', run: () => recuperer(d) }] : []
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
    if (n.deleted_at) return n.role === 'owner' ? [{ label: 'Restaurer', run: () => recuperer(n) }] : []
    const items: MenuItem[] = [{ label: 'Ouvrir', run: () => router.go(hrefNote(n.id)) }]
    if (n.role !== 'read') items.push({ label: 'Déplacer…', run: () => (fenetre = { type: 'deplacer', genre: 'note', id: n.id }) })
    if (n.role === 'owner') items.push({ label: 'Partager…', run: () => (fenetre = { type: 'partager', genre: 'note', id: n.id }) })
    if (n.role !== 'read') items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void jeter(n) })
    return items
  }

  async function viderCorbeille() {
    const ok = await confirmer({ titre: 'Vider la corbeille ?', message: 'Les notes, dossiers et fichiers joints de ta corbeille seront effacés définitivement.', action: 'Vider', destructif: true })
    if (!ok) return
    if (await griffon.viderCorbeille()) notify.ok('Corbeille vidée.')
    else notify.fail(griffon.erreur || 'La corbeille n’a pas pu être vidée.')
  }

  function chercher(saisie: string) {
    const q = saisie.trim()
    if (!q) return vue === 'recherche' ? router.remonter(hrefs.griffon()) : undefined
    demandee = q
    if (vue === 'recherche') router.remplacer(hrefRecherche(q, filtre.tag))
    else router.go(hrefRecherche(q))
  }

  function valider() {
    if (!recherche.trim()) return
    chercher(recherche)
    void vive.premier(recherche, (r) => router.go(hrefNote(r.id)))
  }

  const lignes = (notes: Note[]): Ligne[] => notes.map((note) => ({ note }))
  const dossier = $derived(vue === 'dossier' && id ? griffon.dossiers[id] : undefined)
  const notesTag = $derived(vue === 'tag' && id ? griffon.liste.filter((n) => !n.deleted_at && n.tags.includes(id.toLowerCase())).sort((a, b) => b.updated_at.localeCompare(a.updated_at)) : [])
  let enLigne = $state(navigator.onLine)
  const recentes = $derived(griffon.recentes.slice(0, 10))
  const statut = $derived(griffon.reseau === 'hors-ligne' ? { texte: `${enLigne ? 'Griffon ne répond pas' : 'Hors ligne'}${griffon.enAttente ? ` · ${griffon.enAttente} en attente` : ''}`, classe: 'grf-statut--hors' } : griffon.enAttente || griffon.synchronisation ? { texte: 'Enregistrement…', classe: '' } : { texte: 'Enregistré', classe: 'grf-statut--ok' })
  const note = $derived(vue === 'note' && id ? griffon.notes[id] : undefined)
  const corbeillePleine = $derived(!!(griffon.corbeille.notes.length || griffon.corbeille.dossiers.length))
  const vierge = $derived(griffon.charge && vue === 'accueil' && !griffon.liste.length && !Object.keys(griffon.dossiers).length)
  const titre = $derived(note ? note.title || 'Sans titre' : dossier ? dossier.name : vue === 'tag' ? `#${id}` : { recherche: 'Recherche', partages: 'Partagées avec moi', corbeille: 'Corbeille', lien: 'Note introuvable' }[vue as string] ?? 'Mes notes')
  const parent = $derived(griffon.dossiers[(note ? note.folder_id : dossier?.parent_id) ?? ''])
  const racine = $derived((note ?? dossier)?.role !== 'owner' && (note ?? dossier) ? { label: 'Partagées avec moi', href: hrefs.griffon('partages') } : { label: 'Mes notes', href: hrefs.griffon() })
  const retour = $derived(note?.deleted_at ? { label: 'Corbeille', href: hrefs.griffon('corbeille') } : parent ? { label: parent.name, href: hrefDossier(parent.id) } : note || dossier || vue === 'tag' || vue === 'lien' ? racine : undefined)
  const lieu = $derived([note || parent ? retour?.label : '', vue === 'tag' ? pluriel(notesTag.length, 'note') : '', (note ?? dossier)?.role === 'read' ? 'Lecture seule' : ''].filter(Boolean).join(' · '))
  const montrerStatut = $derived(note ? note.role !== 'read' : statut.classe !== 'grf-statut--ok')
</script>

{#snippet restaurer(x: Note | Dossier)}
  {#if x.role === 'owner'}
    <Bouton variante="contour" compact onclick={() => recuperer(x)}><Icon name="retablis" size={14} />Restaurer</Bouton>
  {/if}
{/snippet}

{#snippet detail()}{lieu}{#if montrerStatut}{lieu ? ' · ' : ''}<span class="grf-statut {statut.classe}" role="status" title={griffon.erreur || undefined}>{statut.texte}</span>{/if}{/snippet}
{#snippet outils()}
  {#if dossier}{#if menuDossier(dossier).length}<BoutonIcone icone="more" label="Options du dossier" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menuDossier(dossier))} />{/if}
  {:else}
    {#if vue === 'corbeille' && corbeillePleine}<Bouton variante="contour" compact danger onclick={() => void viderCorbeille()} aria-label="Vider la corbeille">Vider</Bouton>{/if}
    {#if !retour}<Bouton variante="contour" compact icone="dossier" class="grf-arbre-bouton" aria-expanded={arbre} onclick={() => (arbre = !arbre)}>Dossiers</Bouton>{/if}
  {/if}
{/snippet}
{#snippet action()}<Bouton icone="plus" onclick={() => nouvelleNote()}>Écrire une note</Bouton>{/snippet}

<div class="grf" data-vue={vue} data-arbre={arbre ? 'ouvert' : 'ferme'}>
  <Entete {titre} {retour} detail={lieu || montrerStatut ? detail : undefined} {outils} action={vue === 'corbeille' || vue === 'lien' || vierge ? undefined : action}
    recherche={{ label: 'Rechercher dans les notes', maxlength: 200, delai: DELAI_RECHERCHE, valeur: recherche, oninput: (v) => (recherche = v), onrecherche: chercher, onkeydown: (e) => { if (e.key === 'Enter') valider() }, onfermer: () => { if (vue === 'recherche') router.remonter(hrefs.griffon()) } }} />
  <aside class="grf-cote" aria-label="Dossiers de Griffon">
    <nav class="side-list grf-cote-liste" aria-label="Dossiers et tags">
      <div class="grf-cote-tete"><p class="grf-cote-titre">Dossiers</p><Bouton variante="discret" compact icone="plus" onclick={() => void nouveauDossier(null)}>Créer un dossier</Bouton></div>
      <GriffonArbre parent={null} actif={dossierActif} {ouverts} menu={menuDossier} />
      {#if griffon.lu && !griffon.sousDossiers(null).length}<p class="grf-cote-vide">Aucun dossier.</p>{/if}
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
    <div class="grf-defile" use:garderPlace>
      {#if !griffon.lu && !(vue === 'note' && id && griffon.notes[id])}
        <Attente titre={enLigne ? 'Griffon ne répond pas' : 'Tu n’as pas de connexion'} texte="Ouverture de tes notes…" erreur={griffon.erreur || (griffon.reseau === 'hors-ligne' && 'Tes notes ne sont pas encore sur cet appareil. Elles s’affichent ici dès que ça revient.') || !!app.pannes.griffon} reessayer={relire} />
      {:else if vue === 'note' && id && griffon.notes[id]}
        {#key id}
          <GriffonNote {id} ondeplacer={() => (fenetre = { type: 'deplacer', genre: 'note', id })} onpartager={() => (fenetre = { type: 'partager', genre: 'note', id })} />
        {/key}
      {:else if vue === 'dossier' && dossier}
        <section class="grf-page">
          <GriffonPersonnes genre="folder" id={dossier.id} role={dossier.role} onpartager={() => (fenetre = { type: 'partager', genre: 'folder', id: dossier.id })} />
          <GriffonListe dossiers={griffon.sousDossiers(dossier.id)} notes={lignes(griffon.notesDe(dossier.id))} vide="Ce dossier est vide." {menuDossier} {menuNote} />
        </section>
      {:else if vue === 'tag' && id}
        <section class="grf-page">
          <GriffonListe notes={lignes(notesTag)} vide="Aucune note ne porte ce tag." {menuNote} />
        </section>
      {:else if vue === 'recherche'}
        <section class="grf-page">
          {#if rechercheLocale}<p class="v-note">{enLigne ? 'Griffon ne répond pas' : 'Hors ligne'} : recherche dans les notes gardées sur cet appareil.</p>{/if}
          {#if !filtre.q}<p class="grf-vide">Tape un mot dans la barre de recherche.</p>
          {:else if vive.erreur || !resultats}<Attente texte="Recherche…" erreur={vive.erreur} reessayer={() => vive.lancer(filtre.q)} />
          {:else}<GriffonListe notes={resultats} vide="Aucune note ne correspond." {menuNote} />{/if}
        </section>
      {:else if vue === 'partages'}
        <section class="grf-page">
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
                      <span class="grf-item-corps"><strong class="v-ell">{'name' in cible ? cible.name : cible.title || 'Sans titre'}</strong><small>Avec {app.nomDuCompte(p.account, p.name || p.email)} · {p.role === 'write' ? 'peut modifier' : 'peut lire'}</small></span>
                    </a>
                    <BoutonIcone icone="reglages" label="Gérer le partage" tailleIcone={16} onclick={() => (fenetre = { type: 'partager', genre: p.kind, id: p.target_id })} />
                  </li>
                {/if}
              {/each}
            </ul>
          {/if}
          {#if !griffon.partages}<Attente texte="Lecture de ce que tu partages…" erreur={griffon.erreurPartages} reessayer={() => griffon.chargerPartages()} />{/if}
        </section>
      {:else if vue === 'corbeille'}
        <section class="grf-page">
          <p class="v-note">Les éléments supprimés y restent quelques semaines avant d’être effacés.</p>
          <GriffonListe dossiers={griffon.corbeille.dossiers} notes={lignes(griffon.corbeille.notes)} vide="La corbeille est vide." {menuDossier} {menuNote} action={restaurer} />
        </section>
      {:else if vue === 'lien' && id}
        <section class="grf-etat">
          <h2>Aucune note « {id} »</h2>
          <p>Ce lien pointe vers une note qui n’existe pas encore.</p>
          <Bouton onclick={() => nouvelleNote(null, id.slice(0, 300))}><Icon name="plus" size={16} />Créer « {id} »</Bouton>
        </section>
      {:else}
        <section class="grf-page">
          {#if vierge}
            <div class="grf-etat">
              <span class="grf-rond"><Icon name="griffon" size={26} /></span>
              <h2>Ta première note</h2>
              <p>Écris en Markdown enrichi : tâches, encadrés, liens entre notes avec [[titre]], images et aperçus de liens. Tout reste lisible hors ligne.</p>
              <Bouton onclick={() => nouvelleNote(null)}><Icon name="plus" size={16} />Écrire une note</Bouton>
            </div>
          {:else}
            <GriffonListe dossiers={griffon.sousDossiers(null)} notes={lignes(griffon.notesDe(null))} vide="Aucune note à la racine." {menuDossier} {menuNote} />
            {#if recentes.some((n) => n.folder_id)}
              <h2 class="grf-sous-titre">Récentes</h2>
              <GriffonListe notes={lignes(recentes)} {menuNote} />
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
