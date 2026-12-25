<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, EtatVide, Segments, Squelette, confirmer, menuFrom, pluriel, saisir, type MenuItem, Attente, Progression } from '@plbls/ui-svelte'
  import { untrack, tick } from 'svelte'
  import { MediaQuery, SvelteSet } from 'svelte/reactivity'
  import Entete from '../../components/Entete.svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { message, pelliculeApi, type Album, type Media, type Recherche } from './api'
  import { analyseur } from './analyseur.svelte'
  import PelliculeAlbums from './PelliculeAlbums.svelte'
  import PelliculeAlbumsCartes from './PelliculeAlbumsCartes.svelte'
  import PelliculeAnalyse from './PelliculeAnalyse.svelte'
  import PelliculeCarte from './PelliculeCarte.svelte'
  import PelliculeFrise from './PelliculeFrise.svelte'
  import PelliculeGestes, { type Geste } from './PelliculeGestes.svelte'
  import PelliculePersonnes from './PelliculePersonnes.svelte'
  import PelliculeSouvenirs from './PelliculeSouvenirs.svelte'
  import PelliculeGrille from './PelliculeGrille.svelte'
  import PelliculeImport from './PelliculeImport.svelte'
  import PelliculePartage from './PelliculePartage.svelte'
  import PelliculeVersAlbum from './PelliculeVersAlbum.svelte'
  import PelliculeVisionneuse from './PelliculeVisionneuse.svelte'
  import { pellicule } from './pellicule.svelte'
  import { FILTRE, aPreparer, albumsNommes, dansZone, joursRestants, vueDe } from './vues'

  let { section, id }: { section?: string; id?: string } = $props()

  const vue = $derived(vueDe(section, id))
  const filtre = $derived(vue in FILTRE ? FILTRE[vue as keyof typeof FILTRE] : null)
  const visages = $derived(router.parametre('visages') as '' | 'solo' | 'group')
  const ensemble = $derived(vue === 'personne' && !!id?.includes(','))
  const zone = $derived(vue === 'carte' ? router.parametre('zone') : '')
  const recherche = $derived<Recherche | null>(zone ? { zone } : vue === 'recherche' && id ? { q: id } : vue === 'personne' && id ? { person: id, ...(visages && !ensemble ? { faces: visages } : {}) } : null)
  const liste = $derived(filtre ? pellicule.listes[filtre] : recherche ? pellicule.resultats : null)
  const personne = $derived(vue === 'personne' ? pellicule.personnes?.find((p) => p.id === id) : undefined)
  const nomsEnsemble = $derived(ensemble ? (id ?? '').split(',').map((x) => pellicule.personnes?.find((p) => p.id === x)?.name ?? 'Sans nom') : [])
  const detail = $derived(vue === 'album' && pellicule.album?.album.id === id ? pellicule.album : null)
  const medias = $derived(liste ? (zone ? liste.media.filter((m) => dansZone(m, zone)) : liste.media) : (detail?.media ?? []))
  const albumsTrouves = $derived(vue === 'recherche' && id ? albumsNommes(pellicule.albums ?? [], id) : [])
  const telephone = new MediaQuery('max-width: 720px')
  const choisis = new SvelteSet<string>()
  const selection = $derived(medias.filter((m) => choisis.has(m.id)))
  const peutAjouter = $derived(!detail || detail.album.role !== 'read')

  let ouvert = $state<string | null>(null)
  let ouvertDans = $state<Media[] | null>(null)
  let q = $state(untrack(() => (section === 'recherche' ? (id ?? '') : '')))
  let demande: string | null = null
  let importer = $state(false)
  let partage = $state(false)
  let pourAlbum = $state<Album | null>(null)
  let occupe = $state(false)

  $effect(() => {
    const ici = `${vue}/${id ?? ''}/${zone}`
    untrack(() => { choisis.clear(); ouvert = null; ouvertDans = null; partage = false; if (vue !== 'photos') pourAlbum = null; void ici })
  })

  $effect(() => {
    const mot = vue === 'recherche' ? (id ?? '') : ''
    untrack(() => { if (mot !== demande || vue !== 'recherche') q = mot; demande = null })
  })
  const enSelection = $derived(choisis.size > 0)
  $effect(() => { if (enSelection) return fermableParRetour(() => choisis.clear()) })

  $effect(() => { const r = recherche; if (r) untrack(() => void pellicule.chercher(r)) })
  $effect(() => { if (vue === 'photos' && !pellicule.frise) untrack(() => void pellicule.chargerAccueil()) })
  $effect(() => { if (vue === 'carte' && !pellicule.lieux) untrack(() => void pellicule.chargerLieux()) })
  $effect(() => { if (vue === 'recherche' && !pellicule.albums) untrack(() => void pellicule.chargerAlbums()) })
  $effect(() => { if (vue === 'personne' && !pellicule.personnes) untrack(() => void pellicule.chargerPersonnes()) })
  $effect(() => untrack(() => void pellicule.verifierImportInterrompu()))
  $effect(() => () => pellicule.arreterSuivi())
  $effect(() => { if (!pellicule.importEnCours) untrack(() => void pellicule.suivreTraitement()) })
  $effect(() => { if (analyseur.actif) untrack(() => void analyseur.lancer()) })

  function chercher(v: string) {
    demande = v.trim()
    const href = hrefs.pellicule('recherche', v.trim() || undefined)
    if (vue === 'recherche') router.remplacer(href)
    else if (v.trim()) router.go(href)
  }

  const ouvrir = (m: Media, dans: Media[] | null = null) => { ouvertDans = dans; ouvert = m.id }

  $effect(() => { const f = filtre; if (f && !pellicule.listes[f].charge) untrack(() => void pellicule.charger(f)) })
  $effect(() => { const a = vue === 'album' ? id : undefined; if (a) untrack(() => void pellicule.chargerAlbum(a)) })

  const TITRES = { photos: 'Photos', favoris: 'Favoris', archive: 'Archive', corbeille: 'Corbeille', albums: 'Albums', album: 'Album', recherche: 'Recherche', personnes: 'Personnes', personne: 'Personne', carte: 'Carte' }

  const choisir = (ids: string[], oui: boolean) => { for (const x of ids) if (oui) choisis.add(x); else choisis.delete(x) }

  async function agir(travail: () => Promise<unknown>, vider = true) {
    occupe = true
    try { await travail(); if (vider) choisis.clear() } catch (e) { notify.fail(message(e, e instanceof Error ? e.message : 'Action impossible.')) } finally { occupe = false }
  }

  async function corbeille(liste: Media[]) {
    if (!liste.length) return
    const n = liste.length
    if (liste.some((m) => m.device) && !(await confirmer({ titre: n > 1 ? `Mettre ${n} éléments à la corbeille ?` : 'Mettre à la corbeille ?', message: n > 1 ? 'La corbeille les garde 30 jours. Ce qui vient de ton téléphone y sera aussi supprimé.' : 'La corbeille la garde 30 jours. Elle sera aussi supprimée de ton téléphone.', action: 'Mettre à la corbeille', destructif: true }))) return
    await agir(() => pellicule.jeter(liste))
  }

  const ALBUMS_AU_MENU = 10
  let aRanger = $state<Media[] | null>(null)

  const ajouter = (liste: Media[], a: Album) => agir(async () => {
    const n = await pellicule.ajouterAuAlbum(a, liste)
    notify.ok(`${pluriel(n, 'élément ajouté', 'éléments ajoutés')} à « ${a.name} »`, { label: 'Ouvrir', run: () => router.go(hrefs.pellicule('album', a.id)) })
  })

  async function dansUnNouvelAlbum(liste: Media[]) {
    const nom = (await saisir({ titre: 'Créer un album', action: 'Créer', saisie: { label: 'Nom de l’album' } }))?.trim()
    if (nom) await agir(async () => ajouter(liste, await pellicule.creerAlbum(nom)), false)
  }

  const rangeables = $derived((pellicule.albums ?? []).filter((a) => a.role !== 'read'))

  function choisirPour(a: Album) {
    router.go(hrefs.pellicule())
    pourAlbum = a
  }

  async function ajouterPour(a: Album) {
    await agir(async () => {
      const n = await pellicule.ajouterAuAlbum(a, selection)
      notify.ok(`${pluriel(n, 'élément ajouté', 'éléments ajoutés')} à « ${a.name} »`)
      router.go(hrefs.pellicule('album', a.id))
    })
  }

  async function fermerPhoto() {
    const vue = ouvert
    ouvert = null
    await tick()
    document.querySelector<HTMLElement>(`.pel-tuile[data-id="${vue}"] .pel-tuile-ouvrir`)?.focus()
  }

  async function versAlbum(liste: Media[], el: HTMLElement) {
    if (!pellicule.albums) await pellicule.chargerAlbums()
    if (!pellicule.albums) return notify.fail(pellicule.erreurAlbums)
    if (rangeables.length > ALBUMS_AU_MENU) { aRanger = liste; return }
    const entrees: MenuItem[] = [{ label: 'Créer un album', run: () => void dansUnNouvelAlbum(liste) }]
    menuFrom(el, entrees.concat(rangeables.map((a, i) => ({ label: a.name, sep: i === 0, run: () => void ajouter(liste, a) }))))
  }

  async function effacer(liste: Media[]) {
    const n = liste.length
    if (n === medias.length && !pellicule.listes.trash.next) return viderCorbeille()
    if (!(await confirmer({ titre: n > 1 ? `Supprimer ${n} éléments pour de bon ?` : 'Supprimer pour de bon ?', message: n > 1 ? 'Ils sont effacés définitivement, originaux compris.' : 'L’élément est effacé définitivement, original compris.', action: 'Supprimer', destructif: true }))) return
    await agir(() => pellicule.effacer(liste))
  }

  async function viderCorbeille() {
    if (!(await confirmer({ titre: 'Vider la corbeille ?', message: 'Les photos et vidéos de la corbeille sont effacées pour de bon, originaux compris.', action: 'Vider', destructif: true }))) return
    await agir(() => pellicule.viderCorbeille())
  }

  async function retirerDeAlbum(liste: Media[]) {
    const a = detail?.album
    if (!a) return
    await agir(async () => {
      await pellicule.retirerDeAlbum(liste)
      notify.annulable(`${pluriel(liste.length, 'élément retiré', 'éléments retirés')} de « ${a.name} ».`, () => pellicule.ajouterAuAlbum(a, liste))
    })
  }

  const relireListe = (suite = false) => (filtre ? pellicule.charger(filtre, suite) : recherche ? pellicule.chercher(recherche, suite) : id ? pellicule.chargerAlbum(id) : Promise.resolve())

  function menuPersonne(): MenuItem[] {
    const p = personne
    if (!p) return []
    const autres = (pellicule.personnes ?? []).filter((x) => x.id !== p.id && x.name)
    return [
      { label: p.name ? 'Renommer' : 'Donner un nom', run: async () => {
        const nom = await saisir({ titre: 'Nom de la personne', action: 'Enregistrer', saisie: { label: 'Nom', valeur: p.name ?? '' } })
        if (nom !== null && nom !== undefined) await agir(() => pellicule.renommerPersonne(p, nom.trim() || null), false)
      } },
      ...autres.slice(0, 12).map((a, k) => ({ label: `C’est ${a.name}`, sep: k === 0, run: async () => {
        if (!(await confirmer({ titre: `Fusionner avec ${a.name} ?`, message: 'Les photos de cette personne rejoignent celles de l’autre.', action: 'Fusionner' }))) return
        await agir(async () => { await pellicule.fusionnerPersonne(p, a); router.go(hrefs.pellicule('personnes', a.id)) }, false)
      } })),
      { label: 'Ignorer cette personne', sep: true, run: async () => {
        await agir(async () => { await pellicule.masquer(p, true); router.remonter(hrefs.pellicule('personnes')); notify.annulable(`« ${p.name ?? 'Sans nom'} » ignorée. Ses photos restent.`, () => pellicule.masquer(p, false)) }, false)
      } },
    ]
  }

  function menuAlbum(): MenuItem[] {
    const d = detail
    if (!d || d.album.role !== 'owner') return []
    return [
      { label: 'Partager…', run: () => (partage = true) },
      { label: 'Renommer', run: async () => {
        const nom = (await saisir({ titre: 'Renommer l’album', action: 'Renommer', saisie: { label: 'Nom', valeur: d.album.name } }))?.trim()
        if (nom) await agir(async () => { d.album = await pelliculeApi.modifierAlbum(d.album.id, { name: nom }); void pellicule.chargerAlbums() })
      } },
      ...(selection.length === 1 ? [{ label: 'Utiliser comme couverture', run: () => void agir(async () => { d.album = await pelliculeApi.modifierAlbum(d.album.id, { cover_id: selection[0].id }); void pellicule.chargerAlbums() }) }] : []),
      { label: 'Supprimer l’album', danger: true, sep: true, run: async () => {
        if (!(await confirmer({ titre: `Supprimer « ${d.album.name} » ?`, message: 'Les photos restent dans ta photothèque.', action: 'Supprimer', destructif: true }))) return
        await agir(async () => { await pelliculeApi.supprimerAlbum(d.album.id); pellicule.albums = (pellicule.albums ?? []).filter((a) => a.id !== d.album.id); router.remonter(hrefs.pellicule('albums')) })
      } },
    ]
  }

  let boutonMenu = $state<HTMLButtonElement>()
  let boutonPersonne = $state<HTMLButtonElement>()
  const ici = $derived(!zone ? 0 : liste?.charge && !liste.next ? medias.length : (pellicule.lieux?.filter((l) => dansZone(l, zone)).length ?? medias.length))
  const titre = $derived(zone ? `${pluriel(ici, 'photo')} ici` : vue === 'album' ? (detail?.album.name ?? 'Album') : vue === 'personne' ? (ensemble ? nomsEnsemble.join(' et ') : (personne?.name ?? 'Sans nom')) : TITRES[vue])
  const retour = $derived(zone ? { label: 'Carte', href: hrefs.pellicule('carte') } : vue === 'album' ? { label: 'Albums', href: hrefs.pellicule('albums') } : vue === 'personne' ? { label: 'Personnes', href: hrefs.pellicule('personnes') } : undefined)
  const importable = $derived((vue === 'photos' && !(liste?.charge && !medias.length)) || vue === 'favoris' || vue === 'archive' || (vue === 'album' && peutAjouter && !!medias.length))
  const selectionAMoi = $derived(selection.every((m) => pellicule.aMoi(m)))
  const enRoute = $derived(pellicule.imports.filter((i) => i.suivi.etat !== 'fini' && i.suivi.etat !== 'present').length)
  const rates = $derived(pellicule.imports.filter((i) => i.suivi.etat === 'erreur').length)
  const tousFavoris = $derived(selection.length > 0 && selection.every((m) => m.favorite))
  const tousArchives = $derived(selection.length > 0 && selection.every((m) => m.archived))

  const gestes = $derived.by((): Geste[] => {
    if (!selection.length) return []
    if (vue === 'corbeille') return [
      { icone: 'retablis', nom: 'Restaurer', texte: 'plein', off: occupe, run: () => void agir(() => pellicule.recuperer(selection)) },
      { icone: 'corbeille', nom: 'Supprimer', texte: 'plein', danger: true, off: occupe, run: () => void effacer(selection) },
    ]
    const a = pourAlbum
    const liste: Geste[] = a ? [{ icone: 'ok', nom: 'Ajouter', label: `Ajouter à « ${a.name} »`, texte: 'plein', off: occupe, run: () => void ajouterPour(a) }] : []
    if (selectionAMoi) {
      liste.push({ icone: tousFavoris ? 'coeurplein' : 'coeur', nom: 'Favori', label: tousFavoris ? 'Retirer des favoris' : 'Ajouter aux favoris', off: occupe, run: () => void agir(async () => { for (const m of selection) await pellicule.modifier(m, { favorite: !tousFavoris }) }, false) })
      liste.push({ icone: 'plus', nom: 'Album', label: 'Ajouter à un album', off: occupe, run: (el) => void versAlbum(selection, el) })
      if (pellicule.retoucheCopiee) liste.push({ icone: 'pinceau', nom: 'Coller', label: 'Coller la retouche', off: occupe, run: () => void agir(async () => { const n = await pellicule.collerRetouche(selection); notify.ok(`Retouche collée sur ${pluriel(n, 'photo')}.`) }) })
    }
    if (!detail) liste.push(
      { icone: 'boite', nom: tousArchives ? 'Désarchiver' : 'Archiver', off: occupe, run: () => void agir(() => pellicule.archiver(selection, !tousArchives)) },
      { icone: 'corbeille', nom: 'Corbeille', label: 'Mettre à la corbeille', off: occupe, run: () => void corbeille(selection) },
    )
    else if (detail.album.role === 'owner' || (detail.album.role === 'add' && selectionAMoi)) liste.push({ icone: 'x', nom: 'Retirer', label: 'Retirer de l’album', texte: 'contour', off: occupe, run: () => void retirerDeAlbum(selection) })
    return liste
  })
</script>

<svelte:window onkeydown={(e) => { const c = e.target as HTMLElement; if (e.key === 'Escape' && !e.defaultPrevented && !ouvert && (c === document.body || c.closest('.pel'))) choisis.clear() }} />

{#snippet outils()}
  {#if vue === 'personne' && personne}<BoutonIcone icone="more" label="Options de la personne" bind:element={boutonPersonne} onclick={() => menuFrom(boutonPersonne!, menuPersonne())} />{/if}
  {#if detail?.album.role === 'owner'}<Bouton compact variante="contour" icone="gens" class="pel-partager" onclick={() => (partage = true)}>Partager</Bouton>{/if}
  {#if menuAlbum().length}<BoutonIcone icone="more" label="Options de l’album" bind:element={boutonMenu} onclick={() => menuFrom(boutonMenu!, menuAlbum())} />{/if}
  {#if vue === 'corbeille' && medias.length}<Bouton compact variante="contour" danger occupe={occupe} onclick={viderCorbeille} aria-label="Vider la corbeille">Vider</Bouton>{/if}
{/snippet}
{#snippet importation()}<Bouton icone="envoie" onclick={() => (importer = true)}>Importer{#if pellicule.importEnCours}…{/if}</Bouton>{/snippet}

<div class="pel">
  {#if selection.length}
    <header class="pel-barre">
      <BoutonIcone icone="x" label="Annuler la sélection" onclick={() => choisis.clear()} />
      <span class="grow pel-barre-titre">{pluriel(selection.length, 'photo choisie', 'photos choisies')}</span>
      {#if selection.length < medias.length}<Bouton compact variante="contour" aria-label="Tout sélectionner" onclick={() => choisir(medias.map((m) => m.id), true)}>{telephone.current ? 'Tout' : 'Tout sélectionner'}</Bouton>{/if}
      {#if !telephone.current}
        {#each gestes as g (g.icone)}
          {#if g.texte}<Bouton compact variante={g.texte} danger={g.danger} icone={g.icone === 'retablis' || g.icone === 'corbeille' ? g.icone : undefined} disabled={g.off} onclick={(e) => g.run(e.currentTarget as HTMLButtonElement)}>{g.label ?? g.nom}</Bouton>
          {:else}<BoutonIcone icone={g.icone} label={g.label ?? g.nom} disabled={g.off} onclick={(e) => g.run(e.currentTarget as HTMLButtonElement)} />{/if}
        {/each}
      {/if}
      {#if menuAlbum().length}<BoutonIcone icone="more" label="Options de l’album" bind:element={boutonMenu} onclick={() => menuFrom(boutonMenu!, menuAlbum())} />{/if}
    </header>
  {:else}
    <Entete {titre} {retour} {outils} detail={vue === 'album' && detail ? pluriel(detail.album.count, 'élément') : undefined} action={importable ? importation : undefined}
      recherche={vue === 'album' ? undefined : { label: 'Rechercher dans tes photos', valeur: q, delai: 400, oninput: (v) => (q = v), onrecherche: chercher, onfermer: () => { if (vue === 'recherche') router.remonter(hrefs.pellicule()) } }} />
  {/if}
  {#if pellicule.imports.length && !importer}
    {@const total = pellicule.imports.length}
    <div class="pel-analyse pel-bandeau" role="group" aria-label="Import en cours">
      <span>{pellicule.importEnCours ? `Import : ${pluriel(total - enRoute, 'photo')} sur ${total}` : `Import terminé : ${rates > 1 ? `${rates} photos ne sont pas arrivées` : '1 photo n’est pas arrivée'}`}</span>
      {#if !pellicule.importEnCours}<Bouton compact onclick={() => pellicule.reessayer()}>Réessayer</Bouton>{/if}
      <Bouton compact variante="contour" onclick={() => (importer = true)}>Voir</Bouton>
      {#if pellicule.importEnCours}<Progression label="Avancement de l’import" valeur={total - enRoute} max={total} />{/if}
    </div>
  {:else if pellicule.importInterrompu}
    {@const n = pellicule.importInterrompu}
    <div class="pel-bandeau">
      <Alerte ton="info" titre="Import interrompu">
        {n > 1 ? `${n} photos ne sont pas arrivées. Choisis-les à nouveau.` : '1 photo n’est pas arrivée. Choisis-la à nouveau.'}
        {#snippet action()}<Bouton compact onclick={() => (importer = true)}>Importer</Bouton><BoutonIcone icone="x" label="Fermer ce message" onclick={() => pellicule.oublierImportInterrompu()} />{/snippet}
      </Alerte>
    </div>
  {/if}

  <div class="pel-defile" use:garderPlace>
    {#if vue === 'albums'}
      <PelliculeAlbums />
    {:else if vue === 'personnes'}
      <PelliculePersonnes />
    {:else if vue === 'carte' && !zone}
      {#if !pellicule.lieux}
        <Attente titre="La carte ne s’affiche pas" texte="Lecture des lieux…" erreur={pellicule.erreurLieux} reessayer={() => pellicule.chargerLieux()} />
      {:else if !pellicule.lieux.length}
        <section class="pel-page"><EtatVide icone="image" titre="Aucune photo localisée" texte="Les photos prises avec la localisation activée apparaissent ici." /></section>
      {:else}
        <PelliculeCarte lieux={pellicule.lieux} onzone={(z) => router.ouvrirFiche('zone', z)} />
      {/if}
    {:else if vue === 'recherche' && !id}
      <section class="pel-page">
        <EtatVide icone="cherche" titre="Rechercher dans tes photos" texte="Une année, un mois, un lieu, un appareil, ce qu’on voit sur la photo (plage, chien, gâteau…) ou le nom d’une personne." />
        <PelliculeAnalyse />
      </section>
    {:else}
      <section class="pel-page">
        {#if vue === 'corbeille'}
          <Alerte ton="info">
            Les éléments sont effacés pour de bon après 30 jours. Ce que tu supprimes sur le téléphone qui a sauvegardé une photo arrive ici aussi, et inversement.
          </Alerte>
        {/if}
        {#if pellicule.traitement?.remaining && vue !== 'corbeille'}
          <div class="pel-analyse" role="status"><span>{aPreparer(pellicule.traitement.remaining, pellicule.traitement.eta_seconds)}</span></div>
        {/if}
        {#if vue === 'personne' && !ensemble}<Segments label="Photos de la personne" options={[{ valeur: '', label: 'Toutes' }, { valeur: 'solo', label: 'Seule' }, { valeur: 'group', label: 'Avec d’autres' }]} valeur={visages} onchange={(v) => router.regler({ visages: v })} />{/if}
        {#if vue === 'photos' && pourAlbum && !selection.length}
          <Alerte ton="info">Choisis des photos à ranger dans « {pourAlbum.name} ».{#snippet action()}<Bouton variante="lien" compact onclick={() => (pourAlbum = null)}>Annuler</Bouton>{/snippet}</Alerte>
        {/if}
        {#if vue === 'photos'}<PelliculeSouvenirs medias={pellicule.souvenirs} onouvrir={ouvrir} />{/if}
        {#if albumsTrouves.length}
          <h2 class="pel-sous-titre">Albums</h2>
          <PelliculeAlbumsCartes albums={albumsTrouves} />
          {#if medias.length}<h2 class="pel-sous-titre">Photos</h2>{/if}
        {/if}
        {#if vue === 'album' && pellicule.albumAbsent}
          <EtatVide icone="image" titre="Album introuvable" texte="Il a été supprimé, ou n’est plus partagé avec toi.">
            {#snippet action()}<Bouton variante="contour" onclick={() => router.go(hrefs.pellicule('albums'))}>Voir mes albums</Bouton>{/snippet}
          </EtatVide>
        {:else if liste ? !liste.charge : !detail}
          <Attente titre={vue === 'album' ? 'Cet album ne s’affiche pas' : 'Les photos ne s’affichent pas'} erreur={liste ? liste.erreur : pellicule.erreurAlbum} reessayer={() => relireListe()}>
            <div class="pel-squelette" role="status" aria-label="Chargement des photos">{#each { length: 24 }, i (i)}<Squelette forme="bloc" />{/each}</div>
          </Attente>
        {:else if !medias.length}
          {#if vue === 'photos'}
            <EtatVide icone="image" titre="Ta pellicule est vide" texte="Importe des photos et des vidéos depuis cet appareil, ou active la sauvegarde sur ton téléphone Android.">
              {#snippet action()}<Bouton icone="envoie" onclick={() => (importer = true)}>Importer</Bouton>{/snippet}
            </EtatVide>
          {:else if albumsTrouves.length}
            <PelliculeAnalyse />
          {:else if recherche}
            <EtatVide icone="cherche" texte={zone ? 'Aucune photo ici.' : vue === 'recherche' ? `Rien ne correspond à « ${id} ».` : (ensemble ? 'Aucune photo où elles sont toutes.' : visages === 'solo' ? 'Aucune photo où elle est seule.' : visages === 'group' ? 'Aucune photo où elle est avec d’autres.' : 'Aucune photo de cette personne.')} />
            {#if vue === 'recherche'}<PelliculeAnalyse />{/if}
          {:else if detail && peutAjouter}
            {@const a = detail.album}
            <EtatVide icone="image" titre="Cet album est vide" texte="Choisis des photos déjà dans Pellicule, ou importes-en.">
              {#snippet action()}<Bouton icone="image" onclick={() => choisirPour(a)}>Choisir des photos</Bouton><Bouton variante="contour" icone="envoie" onclick={() => (importer = true)}>Importer</Bouton>{/snippet}
            </EtatVide>
          {:else}
            <EtatVide icone={vue === 'corbeille' ? 'corbeille' : vue === 'favoris' ? 'coeur' : vue === 'archive' ? 'boite' : 'image'} texte={vue === 'corbeille' ? 'La corbeille est vide.' : vue === 'favoris' ? 'Touche le cœur d’une photo pour la retrouver ici.' : vue === 'archive' ? 'Les photos archivées sortent de la vue Photos et restent ici.' : 'Cet album est vide.'} />
          {/if}
        {:else}
          {#if vue === 'corbeille'}<p class="v-note">Prochain effacement dans {pluriel(Math.min(...medias.map((m) => joursRestants(m.deleted_at ?? ''))), 'jour')}.</p>{/if}
          <PelliculeGrille {medias} {choisis} suite={!!liste?.next} enCours={liste?.enCours} onouvrir={(m) => ouvrir(m)} onchoisir={choisir} onplus={() => relireListe(true)} />
          {#if liste?.erreur}<Attente erreur={liste.erreur} reessayer={() => relireListe(true)} />{/if}
        {/if}
      </section>
    {/if}
  </div>
  {#if vue === 'photos' && pellicule.frise}<PelliculeFrise mois={pellicule.frise} />{/if}
  {#if telephone.current && gestes.length}<PelliculeGestes {gestes} label="Actions sur les photos choisies" />{/if}
</div>

{#if ouvert}
  <PelliculeVisionneuse
    medias={ouvertDans ?? medias}
    id={ouvert}
    onaller={(x) => (ouvert = x)}
    onclose={fermerPhoto}
    onalbum={(m, el) => versAlbum([m], el)}
    ondelete={(m) => corbeille([m])}
    onrestore={(m) => agir(() => pellicule.recuperer([m]))}
  />
{/if}
{#if aRanger}
  {@const liste = aRanger}
  <PelliculeVersAlbum albums={rangeables} onchoisir={(a) => { aRanger = null; void ajouter(liste, a) }} oncreer={() => { aRanger = null; void dansUnNouvelAlbum(liste) }} onclose={() => (aRanger = null)} />
{/if}
{#if importer}<PelliculeImport album={detail?.album} onclose={() => (importer = false)} />{/if}
{#if partage && detail}<PelliculePartage album={detail.album} partages={detail.shares} onchange={(p) => { if (detail) detail.shares = p; void pellicule.chargerAlbums() }} onclose={() => (partage = false)} />{/if}
