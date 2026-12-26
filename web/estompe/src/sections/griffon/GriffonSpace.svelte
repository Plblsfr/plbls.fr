<script lang="ts">
  import { Attente, Icon, confirmer, menuFrom, BoutonIcone, Bouton, pluriel } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import Entete from '../../components/Entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { DELAI_RECHERCHE, RechercheVive } from '../../lib/recherche.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { app } from '../../lib/store.svelte'
  import { subConnu } from '../../lib/services'
  import { notify } from '../../lib/ui'
  import type { Dossier, Note, Resultat } from './api'
  import GriffonDeplacer from './GriffonDeplacer.svelte'
  import GriffonListe, { type Ligne } from './GriffonListe.svelte'
  import GriffonNote from './GriffonNote.svelte'
  import GriffonPartage from './GriffonPartage.svelte'
  import GriffonPersonnes from './GriffonPersonnes.svelte'
  import { menuDossier, menuNote, nouvelleNote, panneau, recuperer } from './gestes.svelte'
  import { chercherLocalement, griffon } from './griffon.svelte'
  import { hrefDossier, hrefNote, hrefRecherche, requeteDe, vueDe } from './vues'

  let { section, id, requete }: { section?: string; id?: string; requete?: string } = $props()

  const vue = $derived(vueDe(section, id))
  const filtre = $derived(requeteDe(requete))
  let recherche = $state('')
  let demandee = ''
  let rechercheLocale = $state(false)
  const vive = new RechercheVive<Resultat>(async (q) => {
    const r = await griffon.chercher(q, filtre.tag || undefined)
    rechercheLocale = r.local
    return r.resultats
  }, 0)
  const resultats = $derived.by<Ligne[]>(() => {
    if (!filtre.q) return []
    const locaux = chercherLocalement(griffon.liste, filtre.q, filtre.tag || undefined)
    const vus = new Set(locaux.map((x) => x.id))
    return [...locaux, ...(vive.resultats ?? []).filter((x) => !vus.has(x.id))].flatMap((x) => (griffon.notes[x.id] && !griffon.notes[x.id].deleted_at ? [{ note: griffon.notes[x.id], extrait: x.snippet }] : []))
  })

  $effect(() => {
    const ici = vue
    untrack(() => { if (ici !== 'recherche') { recherche = demandee = ''; vive.vider() } })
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
      if (c.ligne) notify.fail('Vous avez modifié la même ligne : ta version est dans une copie.', { label: 'Voir ma version', run: () => router.go(hrefNote(c.vers)) })
      else {
        notify.info(`« ${c.titre || 'Sans titre'} » a été modifiée ailleurs : ta version est enregistrée dans une copie.`)
        if (vue === 'note' && id === c.de) router.remplacer(hrefNote(c.vers))
      }
      griffon.oublierConflit(c.de)
    })
  })

  $effect(() => {
    if (vue !== 'lien' || !id || !griffon.lu) return
    const n = griffon.parTitre(id)
    untrack(() => { if (n) router.remplacer(hrefNote(n.id)) })
  })

  async function rattraper(absent: () => boolean, message: string) {
    await griffon.synchroniser()
    if (!absent()) return
    router.remplacer(hrefs.griffon())
    notify.info(message)
  }

  $effect(() => {
    if (vue !== 'note' || !id || !griffon.lu) return
    if (!griffon.notes[id]) untrack(() => void rattraper(() => vue === 'note' && !!id && !griffon.notes[id], 'Cette note n’existe plus.'))
  })

  $effect(() => {
    if (vue !== 'dossier' || !id || !griffon.lu) return
    const d = griffon.dossiers[id]
    if (!d || d.deleted_at) untrack(() => void rattraper(() => vue === 'dossier' && !!id && (!griffon.dossiers[id] || !!griffon.dossiers[id].deleted_at), 'Ce dossier n’existe plus.'))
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
      panneau.fenetre = null
      griffon.arreterBoucle()
      void griffon.sauvegarderMaintenant()
      window.removeEventListener('online', revenu)
      window.removeEventListener('offline', coupe)
      document.removeEventListener('visibilitychange', visibilite)
      window.removeEventListener('pagehide', visibilite)
    }
  })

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
  const note = $derived(vue === 'note' && id ? griffon.notes[id] : undefined)
  const statut = $derived(note && griffon.refus[note.id] ? { texte: 'Non enregistré', classe: 'grf-statut--hors' } : griffon.reseau === 'hors-ligne' ? { texte: `${enLigne ? 'Griffon ne répond pas' : 'Hors ligne'}${griffon.enAttente ? ` · ${griffon.enAttente} en attente` : ''}`, classe: 'grf-statut--hors' } : griffon.enAttente ? { texte: 'Enregistrement…', classe: '' } : { texte: 'Enregistré', classe: 'grf-statut--ok' })
  const partagee = $derived(!!note && (note.role !== 'owner' || [note.id, ...griffon.chemin(note.folder_id).map((d) => d.id)].some((x) => griffon.partages?.given.some((p) => p.target_id === x))))
  const tete = $derived(griffon.recentes.slice(0, 5))
  const rangees = $derived(!!griffon.sousDossiers(null).length || griffon.liste.some((n) => !n.deleted_at && n.folder_id))
  const horsDossier = $derived(griffon.notesDe(null).filter((n) => !tete.includes(n)))

  $effect(() => {
    if (!partagee) return
    const t = setInterval(() => { if (document.visibilityState === 'visible') void griffon.synchroniser() }, 5000)
    return () => clearInterval(t)
  })
  const corbeillePleine = $derived(!!(griffon.corbeille.notes.length || griffon.corbeille.dossiers.length))
  const vierge = $derived(griffon.charge && vue === 'accueil' && !griffon.liste.length && !Object.keys(griffon.dossiers).length)
  const titre = $derived(note ? note.title || 'Sans titre' : dossier ? dossier.name : vue === 'tag' ? `#${id}` : { recherche: 'Recherche', partages: 'Partagées avec moi', corbeille: 'Corbeille', lien: 'Note introuvable' }[vue as string] ?? 'Mes notes')
  const parent = $derived(griffon.dossiers[(note ? note.folder_id : dossier?.parent_id) ?? ''])
  const racine = $derived((note ?? dossier)?.role !== 'owner' && (note ?? dossier) ? { label: 'Partagées avec moi', href: hrefs.griffon('partages') } : { label: 'Mes notes', href: hrefs.griffon() })
  const retour = $derived(note?.deleted_at ? { label: 'Corbeille', href: hrefs.griffon('corbeille') } : parent ? { label: parent.name, href: hrefDossier(parent.id) } : note || dossier || vue === 'tag' || vue === 'lien' ? racine : undefined)
  const lieu = $derived([note || parent ? retour?.label : '', vue === 'tag' ? pluriel(notesTag.length, 'note') : '', (note ?? dossier)?.role === 'read' ? 'Lecture seule' : ''].filter(Boolean).join(' · '))
  const montrerStatut = $derived(note ? note.role !== 'read' || !!griffon.refus[note.id] : statut.classe === 'grf-statut--hors')
</script>

{#snippet restaurer(x: Note | Dossier)}
  {#if x.role === 'owner'}
    <Bouton variante="contour" compact onclick={() => recuperer(x)}><Icon name="retablis" size={14} />Restaurer</Bouton>
  {/if}
{/snippet}

{#snippet detail()}{#if lieu && statut.texte !== 'Non enregistré'}<span class:grf-lieu={montrerStatut}>{lieu}{montrerStatut ? ' · ' : ''}</span>{/if}{#if montrerStatut}<span class="grf-statut {statut.classe}" role="status" title={griffon.erreur || undefined}>{statut.texte}</span>{/if}{/snippet}
{#snippet outils()}
  {#if dossier}{#if menuDossier(dossier).length}<BoutonIcone icone="more" label="Options du dossier" aria-haspopup="menu" onclick={(e) => menuFrom(e.currentTarget, menuDossier(dossier))} />{/if}
  {:else if vue === 'corbeille' && corbeillePleine}<Bouton variante="contour" compact danger onclick={() => void viderCorbeille()} aria-label="Vider la corbeille">Vider</Bouton>{/if}
{/snippet}
{#snippet action()}<Bouton icone="plus" onclick={() => nouvelleNote()}>Écrire une note</Bouton>{/snippet}

<div class="grf" data-vue={vue}>
  <Entete {titre} {retour} detail={lieu || montrerStatut ? detail : undefined} {outils} action={vue === 'corbeille' || vue === 'lien' || vierge ? undefined : action}
    recherche={{ label: 'Rechercher dans les notes', maxlength: 200, delai: DELAI_RECHERCHE, valeur: recherche, oninput: (v) => (recherche = v), onrecherche: chercher, onkeydown: (e) => { if (e.key === 'Enter') valider() }, onfermer: () => { if (vue === 'recherche') router.remonter(hrefs.griffon()) } }} />
  <div class="grf-principal">
    <div class="grf-defile" use:garderPlace>
      {#if !griffon.lu && !(vue === 'note' && id && griffon.notes[id])}
        <Attente titre={enLigne ? 'Griffon ne répond pas' : 'Tu n’as pas de connexion'} texte="Ouverture de tes notes…" erreur={griffon.erreur || (griffon.reseau === 'hors-ligne' && 'Tes notes ne sont pas encore sur cet appareil. Elles s’affichent ici dès que ça revient.') || !!app.pannes.griffon} reessayer={relire} />
      {:else if vue === 'note' && id && griffon.notes[id]}
        {#key id}
          <GriffonNote {id} ondeplacer={() => (panneau.fenetre = { type: 'deplacer', genre: 'note', id })} onpartager={() => (panneau.fenetre = { type: 'partager', genre: 'note', id })} />
        {/key}
      {:else if vue === 'dossier' && dossier}
        <section class="grf-page">
          <GriffonPersonnes genre="folder" id={dossier.id} role={dossier.role} onpartager={() => (panneau.fenetre = { type: 'partager', genre: 'folder', id: dossier.id })} />
          <GriffonListe dossiers={griffon.sousDossiers(dossier.id)} notes={lignes(griffon.notesDe(dossier.id))} vide="Ce dossier est vide." {menuDossier} {menuNote} />
        </section>
      {:else if vue === 'tag' && id}
        <section class="grf-page">
          <GriffonListe notes={lignes(notesTag)} vide="Aucune note ne porte ce mot-clé." {menuNote} />
        </section>
      {:else if vue === 'recherche'}
        <section class="grf-page">
          {#if rechercheLocale}<p class="v-note">{enLigne ? 'Griffon ne répond pas' : 'Hors ligne'} : recherche dans les notes gardées sur cet appareil.</p>{/if}
          {#if !filtre.q}<p class="grf-vide">Tape un mot dans la barre de recherche.</p>
          {:else if !resultats.length && (vive.erreur || !vive.resultats)}<Attente texte="Recherche…" erreur={vive.erreur} reessayer={() => vive.lancer(filtre.q)} />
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
                    <BoutonIcone icone="reglages" label="Gérer le partage" tailleIcone={16} onclick={() => (panneau.fenetre = { type: 'partager', genre: p.kind, id: p.target_id })} />
                  </li>
                {/if}
              {/each}
            </ul>
          {/if}
          {#if !griffon.partages}<Attente texte="Lecture de ce que tu partages…" erreur={griffon.erreurPartages} reessayer={() => griffon.chargerPartages()} />{/if}
        </section>
      {:else if vue === 'corbeille'}
        <section class="grf-page">
          <p class="v-note">Les notes et les dossiers y sont gardés trente jours, puis effacés.</p>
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
              <p>Écris tes listes, tes recettes, tes idées. Coche, ajoute des photos, partage avec qui tu veux. Tout reste lisible sans réseau.</p>
              <Bouton onclick={() => nouvelleNote(null)}><Icon name="plus" size={16} />Écrire une note</Bouton>
            </div>
          {:else if !rangees}
            <GriffonListe notes={lignes(griffon.notesDe(null))} vide="Aucune note pour l’instant." {menuNote} />
          {:else}
            {#if tete.length}
              <h2 class="grf-sous-titre">Récentes</h2>
              <GriffonListe notes={lignes(tete)} {menuNote} />
            {:else}<p class="grf-vide">Aucune note pour l’instant.</p>{/if}
            {#if griffon.sousDossiers(null).length}
              <div class="grf-page-dossiers">
                <h2 class="grf-sous-titre">Dossiers</h2>
                <GriffonListe dossiers={griffon.sousDossiers(null)} {menuDossier} {menuNote} />
              </div>
            {/if}
            {#if horsDossier.length}
              <h2 class="grf-sous-titre">Hors d’un dossier</h2>
              <GriffonListe notes={lignes(horsDossier)} {menuNote} />
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  </div>
</div>

{#if panneau.fenetre?.type === 'deplacer'}
  <GriffonDeplacer genre={panneau.fenetre.genre} id={panneau.fenetre.id} onclose={() => (panneau.fenetre = null)} />
{:else if panneau.fenetre?.type === 'partager'}
  <GriffonPartage genre={panneau.fenetre.genre} id={panneau.fenetre.id} onclose={() => (panneau.fenetre = null)} />
{/if}
