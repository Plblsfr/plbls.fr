<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import { Attente, Bouton, BoutonIcone, EtatVide, Icon, Interrupteur, Progression, menuFrom } from '@plbls/ui-svelte'
  import { renderDocument } from '../estompe/lib/markdown'
  import { platform } from '../../socle/lib/platform'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { copier, enregistrer, menu } from './actions'
  import { texteDuree } from './atelier'
  import { CHOIX_OUTILS, CONTEXTES, ESPACE_IA, type ChoixOutil, LIBELLES_ACTION, citer, numeros, sourcesRecherches, type Source, estModeleSvg, estStrata, extraireSvg, contientImages, nomLisible, nouvelleConversation, projecteurPar, quantification, taille, titreDepuis, LECTURE_DEBORDEMENT, lignesRessources, memoireContexte, placeMemoire, kilo, type Memoire, type Ressources, type Conversation, type Message } from './ia'
  import { appeler, ia, texteErreur } from './ia.svelte'
  import { colonne } from './interface.svelte'
  import IaChamp from './IaChamp.svelte'
  import IaChoixModele from './IaChoixModele.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaImageCoffre from './IaImageCoffre.svelte'
  import IaPanneau from './IaPanneau.svelte'
  import IaPhotoNonLue from './IaPhotoNonLue.svelte'
  import IaPremier from './IaPremier.svelte'
  import IaReglagesModele from './IaReglagesModele.svelte'
  import IaSvg from './IaSvg.svelte'
  import IaTravaux from './IaTravaux.svelte'
  import IaVideoCoffre from './IaVideoCoffre.svelte'

  let { id }: { id?: string } = $props()

  const PLUS_DE = 10_000

  let conv = $state<Conversation | null>(null)
  let panne = $state('')
  let erreur = $state('')
  let modeImage = $state(false)
  let maintenant = $state(Date.now())
  let fil = $state<HTMLElement>()
  let champ = $state<ReturnType<typeof IaChamp>>()
  let boutonOutils = $state<HTMLButtonElement>()
  let boutonActions = $state<HTMLButtonElement>()
  onDestroy(() => colonne.replier())

  const cle = $derived(id ? `c-${id}` : 'nouvelle')
  const saisie = $derived(ia.saisie(cle))
  const modeles = $derived(ia.modelesTexte)
  const projecteurs = $derived(ia.modeles.filter((m) => m.projecteur))
  const actuel = $derived(modeles.find((m) => m.fichier === conv?.modele))
  const vive = $derived(conv ? ia.enCours[conv.id] : undefined)
  const requete = $derived(vive?.requete ?? null)
  const attente = $derived(vive ? maintenant - vive.debut : 0)
  const svgMode = $derived(!!conv && estModeleSvg(conv.modele))
  const charge = $derived(ia.stats && ia.stats.modele === conv?.modele ? ia.stats.valeurs : null)
  const aCherche = $derived(!!conv?.messages.some((m) => m.recherches?.some((r) => !r.echec)))
  const creeImage = $derived(modeImage && ia.imagesPretes && !svgMode)
  const photoNonLue = $derived(!!conv?.modele && !creeImage && !projecteur(conv) && (saisie.pieces.some((p) => p.genre === 'image') || contientImages(conv)))
  let ressources = $state<Ressources | null>(null)
  const lignes = $derived(ressources ? lignesRessources(ressources) : [])
  const deborde = $derived(!!requete && (ressources?.lecture ?? 0) > LECTURE_DEBORDEMENT)

  let memoire = $state<Memoire | null>(null)
  const cache = $derived(actuel ? ia.reglagesModele(actuel.fichier).moteur : null)
  const kv = (jetons: number) => (memoire && cache ? memoireContexte(memoire.gabarit, jetons, cache.cache_k, cache.cache_v) : null)
  const contexteModele = $derived(actuel ? ia.reglagesModele(actuel.fichier).contexte : null)
  const jetonsPrevus = $derived(conv?.contexte ?? contexteModele ?? charge?.contexte ?? null)
  const prevu = $derived(actuel && jetonsPrevus ? kv(jetonsPrevus) : null)
  const utilise = $derived(conv?.messages.findLast((m) => m.jetons)?.jetons ?? null)
  const vitesse = $derived(conv?.messages.findLast((m) => m.vitesse)?.vitesse ?? null)
  const total = $derived(charge?.contexte ?? jetonsPrevus)
  const remplissage = $derived(utilise != null && total ? Math.min(100, Math.round((utilise / total) * 100)) : null)
  const contexteUtilise = $derived(utilise == null ? null : total ? `${kilo(utilise)} sur ${kilo(total)} (${remplissage} %)` : kilo(utilise))
  const place = $derived(actuel && prevu != null && memoire ? placeMemoire(actuel.taille + prevu, memoire) : null)
  const capacite = $derived(memoire?.vram ? { octets: memoire.vram, nom: 'VRAM' } : memoire?.ram ? { octets: memoire.ram, nom: 'RAM' } : null)

  $effect(() => {
    const fichier = colonne.ouverte ? actuel?.fichier : undefined
    memoire = null
    if (!fichier) return
    let fini = false
    void appeler<Memoire>('ia_gabarit', { fichier }).then((m) => { if (!fini) memoire = m }, () => {})
    return () => { fini = true }
  })

  $effect(() => {
    ressources = null
    if (!colonne.ouverte || (!charge && !requete)) return
    let fini = false
    const mesurer = () => void appeler<Ressources>('ia_ressources').then((r) => { if (!fini) ressources = r }, () => {})
    mesurer()
    const minuterie = setInterval(mesurer, 1000)
    return () => { fini = true; clearInterval(minuterie) }
  })

  $effect(() => {
    if (!requete) return
    maintenant = Date.now()
    const minuterie = setInterval(() => (maintenant = Date.now()), 1000)
    return () => clearInterval(minuterie)
  })

  const choixOutils = $derived(conv && !svgMode ? CHOIX_OUTILS.filter((o) => (o.cle === 'web' || o.cle === 'pages' ? !!ia.etat?.outils : o.cle === 'video' ? ia.videosPretes : ia.imagesPretes)) : [])
  const outilActif = (cle: ChoixOutil['cle']) => conv?.[cle] !== false && (cle !== 'pages' || conv?.web !== false)
  const android = platform.id() === 'android'

  async function charger(cible: string | undefined) {
    if (conv && conv.id === cible) return
    erreur = ''
    panne = ''
    modeImage = false
    if (!cible) {
      conv = nouvelleConversation(ia.modeleTexteActif)
      return
    }
    conv = ia.enCours[cible]?.conv ?? null
    if (!conv) {
      try {
        const lue = await ia.lireConversation(cible)
        if (id !== cible) return
        conv = ia.enCours[cible]?.conv ?? lue ?? nouvelleConversation(ia.modeleTexteActif)
      } catch (e) {
        if (id === cible) panne = texteErreur(e)
        return
      }
    }
    champ?.placer()
  }

  $effect(() => {
    const cible = id
    untrack(() => void charger(cible))
  })

  $effect(() => {
    if (!saisie.partir || !conv || conv.id === id || !ia.pret('texte')) return
    untrack(() => {
      ia.ecrire(cle, { partir: false })
      if (conv && !conv.modele) conv.modele = ia.modeleTexteActif
      void envoyer()
    })
  })

  $effect(() => { if (fil && conv?.id) void enBas(true) })

  $effect(() => {
    const dernier = conv?.messages.at(-1)
    void (dernier?.texte, dernier?.reflexion)
    void enBas()
  })

  $effect(() => { if (erreur || photoNonLue) void enBas(true) })

  $effect(() => {
    if (conv && !actuel && modeles.length) conv.modele = ia.modeleTexteActif
  })

  function projecteur(c: Conversation): string | null {
    if (c.projecteur === 'aucun') return null
    if (c.projecteur && projecteurs.some((p) => p.fichier === c.projecteur)) return c.projecteur
    return projecteurPar(c.modele, ia.modeles)
  }

  async function enBas(force = false) {
    await tick()
    if (fil && (force || fil.scrollHeight - fil.scrollTop - fil.clientHeight < 160)) fil.scrollTop = fil.scrollHeight
  }

  async function envoyer() {
    if (!conv || requete) return
    const texte = saisie.texte.trim()
    const pieces = $state.snapshot(saisie.pieces)
    if (!texte && !pieces.length) return
    if (svgMode && !pieces.some((p) => p.genre === 'image')) return void (erreur = 'Joins l’image à redessiner.')
    if (creeImage && !texte) return void (erreur = 'Décris l’image à créer ou ce qu’il faut changer.')
    if (!creeImage && !conv.modele) return void (erreur = 'Choisis d’abord une IA.')
    if (photoNonLue) return void enBas(true)
    erreur = ''
    const message: Message = { role: 'user', texte, ...(pieces.length ? { pieces } : {}), ...(creeImage ? { image: true } : {}) }
    if (!conv.messages.length) conv.titre = titreDepuis(texte || pieces[0].nom)
    conv.messages.push(message)
    ia.ecrire(cle, { texte: '', pieces: [] })
    if (!id) router.remplacer(hrefs.space(ESPACE_IA, `c-${conv.id}`))
    await suivre(ia.envoyer(conv, projecteur(conv), creeImage))
  }

  async function suivre(envoi: Promise<void>) {
    await tick()
    void enBas(true)
    await envoi.catch((e) => (erreur = texteErreur(e)))
    champ?.placer()
  }

  async function relancer() {
    if (!conv || requete || photoNonLue) return
    const i = conv.messages.findLastIndex((m) => m.role === 'user')
    if (i < 0) return
    erreur = ''
    const anciens = $state.snapshot(conv.messages.slice(i + 1)) as Message[]
    conv.messages.splice(i + 1)
    await suivre(ia.envoyer(conv, projecteur(conv), !!conv.messages[i].image && ia.imagesPretes, anciens))
  }

  async function retoucher(nom: string) {
    erreur = ''
    try {
      ia.ecrire(cle, { pieces: [...saisie.pieces, { nom: `${nom}.png`, genre: 'image', contenu: await ia.dataUrlImage(nom) }] })
      if (conv && !projecteur(conv)) modeImage = true
      champ?.placer()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  async function enregistrerReglages() {
    if (conv?.messages.length) await ia.enregistrerConversation($state.snapshot(conv) as Conversation).catch((e) => (erreur = texteErreur(e)))
  }

  function basculerOutil(cle: ChoixOutil['cle'], coche: boolean) {
    if (!conv) return
    conv[cle] = coche
    void enregistrerReglages()
  }

  function menuOutils() {
    if (boutonOutils) menuFrom(boutonOutils, choixOutils.filter((o) => o.cle !== 'pages' || outilActif('web')).map((o) => ({ label: o.label, checked: outilActif(o.cle), run: () => basculerOutil(o.cle, !outilActif(o.cle)) })), true)
  }

  function choisirModele(fichier: string) {
    if (!conv) return
    conv.modele = fichier
    conv.projecteur = null
    erreur = ''
    void ia.enregistrerIndex({ ...ia.index, modele: fichier }).catch((e) => (erreur = texteErreur(e)))
    void enregistrerReglages()
    champ?.placer()
  }

  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })

  completerEntete(() => ({ titre: conv?.titre ?? 'Discussion', detail: !colonne.large ? undefined : aCherche ? 'L’IA a cherché sur internet' : 'Sur cet appareil : rien n’en sort', outils }))
</script>

{#snippet outils()}
  {#if conv?.messages.length && id}<BoutonIcone icone="more" label="Actions" bind:element={boutonActions} onclick={() => { if (boutonActions && conv) menuFrom(boutonActions, menu({ genre: 'discussion', id: conv.id, titre: conv.titre })) }} />{/if}
{/snippet}

{#snippet listeSources(liste: Source[])}
  <ol class="ia-liens">
    {#each liste as x (x.numero)}
      <li><a href={x.url} target="_blank" rel="noopener noreferrer"><span class="ia-cite">{x.numero}</span><span class="v-ell ia-lien-titre">{x.titre}</span><span class="v-note">{x.site}</span></a></li>
    {/each}
  </ol>
{/snippet}

<div class="ia-atelier">
<section class="ia-centre">
{#if !ia.pret('texte')}
  <IaPremier genre="texte" question={saisie.partir ? saisie.texte : ''} pieces={saisie.partir ? saisie.pieces : []} />
{:else if !conv}
  <Attente titre="Cette discussion ne s’ouvre pas" erreur={panne && 'Elle est toujours là. Réessaie dans un instant.'} reessayer={() => charger(id)} texte="Ouverture de la discussion…" />
{:else}
  <div class="ia-fil" bind:this={fil}>
    <div class="ia-colonne">
      {#if !conv.messages.length}
        <EtatVide icone={svgMode ? 'image' : 'etincelle'} texte={svgMode ? 'Joins une image : l’IA la redessine en dessin vectoriel, que tu peux agrandir et modifier. Une image chargée peut demander plusieurs minutes.' : 'Pose une question ou joins des fichiers\u00a0: photos, PDF, Word, texte ou code. Tout reste sur cet appareil.'} />
      {/if}
      {#each conv.messages as m, i (i)}
        {#if i === conv.resume?.jusque && conv.socle !== false && !svgMode}<p class="v-note">L’IA ne garde qu’un résumé des messages au-dessus.</p>{/if}
        <article class="ia-msg {m.role}">
          <span class="ia-avatar" aria-hidden="true"><Icon name={m.role === 'user' ? 'perso' : 'etincelle'} size={14} /></span>
          <div class="ia-corps">
            <span class="plbls-sr-only">{m.role === 'user' ? 'Toi' : 'IA'}</span>
            {#if m.pieces?.length}
              <ul class="ia-pieces">
                {#each m.pieces as p (p.nom)}
                  <li class="v-chip">{#if p.genre === 'image'}<img src={p.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{p.nom}</span></li>
                {/each}
              </ul>
            {/if}
            {#if m.reflexion}
              <details class="ia-reflexion"><summary>Réflexion</summary><p>{m.reflexion}</p></details>
            {/if}
            {#if m.role === 'assistant'}
              {@const sources = sourcesRecherches(m.recherches ?? [])}
              {@const cite = citer(m.texte, m.recherches ?? [])}
              {#each m.recherches ?? [] as r, k (k)}
                {@const premier = numeros(m.recherches ?? [])[k]}
                <details class="ia-reflexion"><summary>Recherche sur internet : « {r.requete} » · {r.echec ? 'sans résultat' : `${r.resultats.length} résultat${r.resultats.length > 1 ? 's' : ''}`}</summary>
                  {#if r.echec}<p>{r.echec}</p>{:else}{@render listeSources(sources.slice(premier - 1, premier - 1 + r.resultats.length))}{/if}
                </details>
              {/each}
              {#if m.texte.includes('<svg')}
                {@const svg = extraireSvg(m.texte)}
                {#if svg}<IaSvg {svg} oncopier={(t) => void copier(t)} />
                {:else if requete && i === conv.messages.length - 1}<span class="v-note">Dessin en cours…</span>
                {:else}<span class="v-note">Le dessin s’est arrêté avant la fin. Augmente la mémoire de la discussion dans les réglages, puis régénère.</span>{/if}
              {:else if m.texte}<div class="ia-texte ia-md">{@html renderDocument(cite.texte)}</div>{/if}
              {#if cite.citees.length}<div class="ia-sources"><span class="v-note">Sources</span>{@render listeSources(cite.citees)}</div>{/if}
              {#if m.images?.length}
                <div class="ia-images-msg">
                  {#each m.images as img (img.nom)}
                    <div class="ia-image-msg"><IaImageCoffre nom={img.nom} alt={img.invite} /><span class="v-note v-ell ia-legende" title={img.invite}>{img.invite}</span><span class="ia-actions"><Bouton variante="discret" compact icone="telecharge" onclick={() => void enregistrer({ genre: 'image', id: img.nom, titre: img.invite })}>Enregistrer</Bouton><Bouton variante="discret" compact icone="crayon" onclick={() => retoucher(img.nom)}>Modifier</Bouton></span></div>
                  {/each}
                </div>
              {/if}
              {#if m.videos?.length}
                <div class="ia-images-msg">
                  {#each m.videos as v (v.nom)}
                    <div class="ia-image-msg"><IaVideoCoffre nom={v.nom} format={v.format} /><span class="v-note v-ell ia-legende" title={v.invite}>{v.invite}</span><span class="ia-actions"><Bouton variante="discret" compact icone="telecharge" onclick={() => void enregistrer({ genre: 'video', id: v.nom, titre: v.invite, format: v.format })}>Enregistrer</Bouton></span></div>
                  {/each}
                </div>
              {/if}
              {#if requete && i === conv.messages.length - 1 && !m.erreur}
                {#if ia.video?.conv === conv.id}
                  <div class="ia-creation"><span class="v-note">Création de la vidéo{ia.video.etape === 'generation' && ia.video.part ? ` : ${Math.round(ia.video.part * 100)} %` : '…'}</span><Progression label="Création de la vidéo" valeur={ia.video.part} max={1} indetermine={ia.video.etape !== 'generation' || !ia.video.part} /></div>
                {:else if ia.generation?.conv === conv.id}
                  <div class="ia-creation"><span class="v-note">{LIBELLES_ACTION[ia.generation.action]}{ia.generation.part ? ` : ${Math.round(ia.generation.part * 100)} %` : '…'}</span><Progression label={LIBELLES_ACTION[ia.generation.action]} valeur={ia.generation.part} max={1} indetermine={!ia.generation.part} /></div>
                {:else if m.outilNom === 'rechercher_web'}<span class="v-note">Recherche sur internet…</span>
                {:else if m.outil !== undefined}<span class="v-note">{m.outilNom === 'creer_video' ? 'Préparation de la vidéo…' : 'Préparation de l’image…'}</span>
                {:else if !m.texte}<span class="v-note" role="status">{charge ? 'Réflexion en cours…' : 'L’IA se charge en mémoire. La première réponse peut prendre une minute.'}</span>{#if attente >= PLUS_DE}<span class="v-note">Depuis {texteDuree(attente)}</span>{/if}{/if}
              {/if}
            {:else}
              <p class="ia-texte">{#if m.image}<Icon name="image" size={14} /> {/if}{m.texte}</p>
            {/if}
            {#if m.erreur === 'Arrêté.'}<p class="v-note">Réponse arrêtée.</p>{:else if m.erreur}<IaErreur brut={m.erreur} />{/if}
            {#if m.role === 'assistant' && !(requete && i === conv.messages.length - 1)}
              <div class="ia-actions">
                {#if m.texte}<Bouton variante="discret" compact icone="copie" onclick={() => void copier(m.texte)}>Copier</Bouton>{/if}
                {#if i === conv.messages.length - 1}<Bouton variante="discret" compact icone="actualise" onclick={relancer}>Régénérer</Bouton>{/if}
              </div>
            {/if}
          </div>
        </article>
      {/each}
      {#if (remplissage ?? 0) >= 90}<p class="v-note" role="status">Cette discussion devient longue. Pour de meilleures réponses, commences-en une nouvelle.</p>{/if}
      {#if photoNonLue}<IaPhotoNonLue onchoisir={choisirModele} />{/if}
      <IaTravaux prefixe="hf-" genre="texte" />
      {#if erreur}<IaErreur brut={erreur} />{/if}
    </div>
  </div>

  <IaChamp bind:this={champ} {cle} mode="discuter" placeholder={svgMode ? 'Joins l’image à redessiner, puis envoie' : creeImage ? 'Décris l’image à créer, ou ce qu’il faut changer sur l’image jointe' : 'Écris ton message'} occupe={!!requete} onenvoyer={envoyer} onarreter={() => conv && ia.arreterConversation(conv.id)}>
    {#snippet outils()}
      {#if choixOutils.length}<BoutonIcone icone="curseurs" label="Ce que l’IA peut faire : {choixOutils.filter((o) => outilActif(o.cle)).length} sur {choixOutils.length}" titre="Ce que l’IA peut faire" bind:element={boutonOutils} onclick={menuOutils} />{/if}
      {#if ia.imagesPretes && !svgMode}<BoutonIcone icone="image" label={modeImage ? 'Revenir à la discussion' : 'Créer une image'} actif={modeImage} onclick={() => { modeImage = !modeImage; champ?.placer() }} />{/if}
      <IaChoixModele options={ia.options(modeles)} actif={conv?.modele ?? ''} genre="texte" desactive={!!requete} onchoisir={choisirModele} />
      <Bouton variante="contour" compact icone="reglages" class="ia-regler" aria-label="Modèle et réglages" aria-expanded={colonne.ouverte} onclick={() => colonne.regler(!colonne.ouverte)}>Réglages</Bouton>
    {/snippet}
  </IaChamp>
{/if}
</section>

{#if conv && ia.pret('texte') && colonne.ouverte}
  <IaPanneau titre="Modèle et réglages" onfermer={() => colonne.regler(false)}>
    <section>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-titre">Titre de la discussion</label>
        <input id="ia-titre" class="plbls-input" bind:value={conv.titre} maxlength="120" onchange={enregistrerReglages} />
      </div>
      {#if !svgMode}
        <div class="plbls-field">
          <label class="plbls-field__label" for="ia-consigne">Consigne permanente</label>
          <textarea id="ia-consigne" class="plbls-input plbls-textarea" rows="3" bind:value={conv.systeme} onchange={enregistrerReglages} placeholder="Par exemple : réponds en deux phrases, tutoie-moi"></textarea>
          <span class="v-note">L’IA la suit dans toute cette discussion.</span>
        </div>
      {/if}
    </section>
    <details class="ia-technique">
      <summary>Détails techniques</summary>
      {#if actuel}
        <p class="ia-detail" title={actuel.fichier}>{[actuel.fichier.split('--').pop(), quantification(actuel.fichier), taille(actuel.taille), projecteur(conv) ? 'lit les images' : null].filter(Boolean).join(' · ')}</p>
        {#if svgMode}<p class="ia-detail">Mode SVG : température 0 à 0,3, contexte 32 k conseillé.{projecteur(conv) ? '' : ' Fichier mmproj requis.'}</p>{/if}
      {/if}
      {#if contexteUtilise || vitesse || lignes.length}
        <p class="ia-ressources" aria-label="Mesures">{#if vitesse}<span><b>Vitesse</b> {nombre(vitesse)} jetons/s</span>{/if}{#if contexteUtilise}<span class:ia-deborde={(remplissage ?? 0) >= 90}><b>Contexte</b> {contexteUtilise}</span>{/if}{#each lignes as l (l.nom)}<span><b>{l.nom}</b> {l.valeur}</span>{/each}{#if deborde}<span class="ia-deborde">Le modèle déborde de la mémoire : il lit le disque</span>{/if}</p>
      {/if}
      <section>
        <h3><label for="ia-ctx">Mémoire de la discussion</label></h3>
        <select id="ia-ctx" class="plbls-input plbls-select" bind:value={conv.contexte} onchange={enregistrerReglages}>
          {#each CONTEXTES as c (c)}
            {@const octets = c === null ? null : kv(c)}
            <option value={c} disabled={c !== null && !!memoire?.gabarit.contexte_max && c > memoire.gabarit.contexte_max}>{c === null ? (contexteModele ? `Celle du modèle (${kilo(contexteModele)})` : 'Automatique') : `${kilo(c)}${octets != null ? ` · ${taille(octets)}` : ''}`}</option>
          {/each}
        </select>
        {#if actuel && prevu != null && capacite}
          <div class="ia-budget" title={`Modèle ${taille(actuel.taille)} + contexte ${taille(prevu)} (cache ${cache?.cache_k ?? 'f16'} / ${cache?.cache_v ?? 'f16'}), estimation haute. Rechargé au message suivant.`}>
            <Progression label="Mémoire prévue" valeur={actuel.taille + prevu} max={capacite.octets} ton={place === 'disque' ? 'danger' : 'encre'} texte={`${taille(actuel.taille + prevu)} sur ${taille(capacite.octets)}`} />
            <div class="ia-ligne"><span class:alerte={place === 'mixte'} class:danger={place === 'disque'}>{taille(actuel.taille + prevu)} / {taille(capacite.octets)} {capacite.nom}</span><span>{place === 'mixte' ? 'déborde en RAM' : place === 'disque' ? 'trop grand' : 'tient'}</span></div>
          </div>
        {/if}
      </section>
      <section>
        <label class="ia-ligne" for="ia-temp"><span>Température</span><span>{nombre(conv.temperature)}</span></label>
        <input id="ia-temp" type="range" min="0" max="2" step="0.1" bind:value={conv.temperature} onchange={enregistrerReglages} />
        {#if projecteurs.length && !estStrata(conv.modele)}
          <select class="plbls-input plbls-select" aria-label="Lecture des photos" bind:value={conv.projecteur} onchange={enregistrerReglages}>
            <option value={null}>{projecteurPar(conv.modele, ia.modeles) ? nomLisible(projecteurPar(conv.modele, ia.modeles) ?? '') : 'Photos : pas de fichier pour les lire'}</option>
            <option value="aucun">Photos : non lues</option>
            {#each projecteurs as p (p.fichier)}<option value={p.fichier}>{nomLisible(p.fichier)}</option>{/each}
          </select>
        {/if}
        {#if !svgMode}
          <Interrupteur checked={conv.socle !== false} onchange={(coche) => { if (conv) { conv.socle = coche; void enregistrerReglages() } }}>Aider les petits modèles</Interrupteur>
          <span class="v-note">Consigne de base (date, langue, style), appels d’outils écrits en texte réparés, réponse vide relancée, répétition ou réflexion interminable coupée, anciens messages résumés quand le contexte se remplit.</span>
        {/if}
      </section>
      {#if actuel && !android && !estStrata(actuel.fichier)}<IaReglagesModele fichier={actuel.fichier} onerreur={(m) => (erreur = m)} />{/if}
    </details>
  </IaPanneau>
{/if}
</div>

<style>
  .ia-ressources { margin: 0; display: flex; flex-wrap: wrap; gap: 4px 14px; font-family: var(--f-mono); font-size: 12px; color: var(--gris); font-variant-numeric: tabular-nums; }
  .ia-ressources b { font-weight: 600; color: var(--encre-2); }
  .ia-deborde { color: var(--attention); }
  .ia-budget { display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
  .ia-budget .alerte { color: var(--attention); }
  .ia-budget .danger { color: var(--danger); }
  .ia-fil { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-6) var(--espace-4); }
  .ia-colonne { max-width: 720px; min-height: 100%; margin: 0 auto; display: flex; flex-direction: column; gap: var(--espace-6); }
  .ia-msg { display: flex; gap: 14px; }
  .ia-avatar { flex: none; width: 28px; height: 28px; border-radius: var(--r-s); display: grid; place-items: center; background: var(--papier-3); color: var(--encre-2); }
  .ia-msg.assistant .ia-avatar { background: var(--rose); color: var(--rose-texte); }
  .ia-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 10px; padding-top: 3px; }
  .ia-texte { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .ia-msg.assistant .ia-texte { white-space: normal; }
  .ia-msg.assistant .ia-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .ia-reflexion { border-left: 2px solid var(--trait-fort); padding-left: 12px; color: var(--gris); font-size: 14px; }
  .ia-reflexion summary { cursor: pointer; }
  .ia-sources { display: flex; flex-direction: column; gap: 4px; }
  .ia-liens { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .ia-liens a { display: flex; align-items: center; gap: 8px; min-width: 0; min-height: max(32px, var(--cible)); padding: 4px 6px; border-radius: var(--r-s); color: inherit; text-decoration: none; }
  .ia-liens a:hover { background: var(--papier-2); }
  .ia-lien-titre { min-width: 0; flex: 0 1 auto; }
  .ia-liens .v-note { flex: none; }
  .ia-msg :global(.ia-cite), .ia-cite { display: inline-flex; align-items: center; justify-content: center; flex: none; min-width: 18px; height: 18px; padding: 0 4px; border-radius: 9px; background: var(--papier-3); color: var(--encre-2); font-size: var(--t-min); font-weight: 600; line-height: 1; text-decoration: none; vertical-align: 2px; }
  .ia-msg :global(a.ia-cite:hover) { background: var(--trait-fort); }
  .ia-reflexion p { white-space: pre-wrap; margin: 6px 0 0; }
  .ia-images-msg { display: flex; flex-wrap: wrap; gap: 12px; }
  .ia-image-msg { margin: 0; display: flex; flex-direction: column; gap: 4px; width: min(320px, 100%); align-items: flex-start; }
  .ia-legende { max-width: 100%; }
  .ia-creation { display: flex; flex-direction: column; gap: 6px; max-width: 320px; }
  .ia-actions { display: flex; flex-wrap: wrap; gap: 4px; margin-left: -8px; color: var(--gris); }
  .ia-reflexion summary { display: flex; align-items: center; min-height: var(--cible); }
</style>
