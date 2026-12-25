<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, Etiquette, EtatVide, Icon, Interrupteur, Progression, menuFrom } from '@plbls/ui-svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { renderDocument } from '../../lib/markdown'
  import { platform } from '../../lib/platform'
  import { hrefs, router } from '../../lib/route.svelte'
  import { CHOIX_OUTILS, CONTEXTES, ESPACE_IA, type ChoixOutil, LIBELLES_ACTION, citer, numeros, sourcesRecherches, type Source, estModeleSvg, estStrata, extraireSvg, contientImages, nomLisible, nouvelleConversation, projecteurPar, quantification, taille, tempsParJeton, titreDepuis, LECTURE_DEBORDEMENT, lignesRessources, memoireContexte, placeMemoire, kilo, type Memoire, type Ressources, type Conversation, type Message, type Piece } from './ia'
  import { appeler, ia, texteErreur } from './ia.svelte'
  import { lirePiece } from './fichiers'
  import IaMoteur from './IaMoteur.svelte'
  import IaImageCoffre from './IaImageCoffre.svelte'
  import IaVideoCoffre from './IaVideoCoffre.svelte'
  import IaReglagesModele from './IaReglagesModele.svelte'
  import IaSvg from './IaSvg.svelte'

  let { id, onmenu }: { id?: string; onmenu: () => void } = $props()

  let conv = $state<Conversation | null>(null)
  let saisie = $state('')
  let pieces = $state<Piece[]>([])
  let erreur = $state('')
  let panneau = $state(false)
  $effect(() => { if (panneau && matchMedia('(max-width: 1180px)').matches) return fermableParRetour(() => (panneau = false)) })
  let lecture = $state(false)
  let modeImage = $state(false)
  let fil = $state<HTMLElement>()
  let champ = $state<HTMLTextAreaElement>()
  let boutonOutils = $state<HTMLButtonElement>()

  const modeles = $derived(ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur))
  const projecteurs = $derived(ia.modeles.filter((m) => m.projecteur))
  const actuel = $derived(modeles.find((m) => m.fichier === conv?.modele))
  const requete = $derived(conv ? (ia.enCours[conv.id]?.requete ?? null) : null)
  const svgMode = $derived(!!conv && estModeleSvg(conv.modele))
  const charge = $derived(ia.stats && ia.stats.modele === conv?.modele ? ia.stats.valeurs : null)
  let ressources = $state<Ressources | null>(null)
  const lignes = $derived(ressources ? lignesRessources(ressources) : [])
  const deborde = $derived(!!requete && (ressources?.lecture ?? 0) > LECTURE_DEBORDEMENT)

  const mesure = $derived(!!charge || !!requete)
  let memoire = $state<Memoire | null>(null)
  const cache = $derived(actuel ? ia.reglagesModele(actuel.fichier).moteur : null)
  const kv = (jetons: number) => (memoire && cache ? memoireContexte(memoire.gabarit, jetons, cache.cache_k, cache.cache_v) : null)
  const contexteModele = $derived(actuel ? ia.reglagesModele(actuel.fichier).contexte : null)
  const jetonsPrevus = $derived(conv?.contexte ?? contexteModele ?? charge?.contexte ?? null)
  const prevu = $derived(actuel && jetonsPrevus ? kv(jetonsPrevus) : null)
  const utilise = $derived(conv?.messages.findLast((m) => m.jetons)?.jetons ?? null)
  const total = $derived(charge?.contexte ?? jetonsPrevus)
  const remplissage = $derived(utilise != null && total ? Math.min(100, Math.round((utilise / total) * 100)) : null)
  const contexteUtilise = $derived(utilise == null ? null : total ? `${kilo(utilise)} / ${kilo(total)} (${remplissage} %)` : kilo(utilise))
  const place = $derived(actuel && prevu != null && memoire ? placeMemoire(actuel.taille + prevu, memoire) : null)
  const capacite = $derived(memoire?.vram ? { octets: memoire.vram, nom: 'VRAM' } : memoire?.ram ? { octets: memoire.ram, nom: 'RAM' } : null)

  $effect(() => {
    const fichier = actuel?.fichier
    memoire = null
    if (!fichier) return
    let fini = false
    void appeler<Memoire>('ia_gabarit', { fichier }).then((m) => { if (!fini) memoire = m }, () => {})
    return () => { fini = true }
  })

  $effect(() => {
    ressources = null
    if (!mesure) return
    let fini = false
    const mesurer = () => void appeler<Ressources>('ia_ressources').then((r) => { if (!fini) ressources = r }, () => {})
    mesurer()
    const minuterie = setInterval(mesurer, 1000)
    return () => { fini = true; clearInterval(minuterie) }
  })
  const choixOutils = $derived(conv && !svgMode ? CHOIX_OUTILS.filter((o) => (o.cle === 'web' || o.cle === 'pages' ? !!ia.etat?.outils : o.cle === 'video' ? ia.videosPretes : ia.imagesPretes)) : [])
  const outilActif = (cle: ChoixOutil['cle']) => conv?.[cle] !== false && (cle !== 'pages' || conv?.web !== false)
  const android = platform.id() === 'android'

  const modeleParDefaut = () => (modeles.some((m) => m.fichier === ia.index.modele) ? ia.index.modele : (modeles[0]?.fichier ?? ''))

  function charger(cible: string | undefined) {
    if (conv && conv.id === cible) return
    erreur = ''
    if (!cible) {
      conv = nouvelleConversation(modeleParDefaut())
      const b = ia.prendreBrouillon('discuter')
      if (b) {
        saisie = b.texte
        pieces = b.pieces
        void tick().then(envoyer)
      }
      return
    }
    if (ia.enCours[cible]) {
      conv = ia.enCours[cible].conv
      void enBas(true)
      return
    }
    conv = null
    void ia.lireConversation(cible).then((c) => {
      if (id === cible) conv = ia.enCours[cible]?.conv ?? c ?? nouvelleConversation(modeleParDefaut())
      void enBas(true)
    })
  }

  $effect(() => {
    const cible = id
    untrack(() => charger(cible))
  })

  $effect(() => { if (fil && conv?.id) void enBas(true) })

  $effect(() => {
    const dernier = conv?.messages.at(-1)
    void (dernier?.texte, dernier?.reflexion)
    void enBas()
  })

  $effect(() => {
    if (conv && !conv.modele && modeles.length) conv.modele = modeleParDefaut()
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

  async function ajouter(fichiers: FileList | File[] | null | undefined) {
    erreur = ''
    lecture = true
    try {
      for (const f of fichiers ?? []) pieces = [...pieces, await lirePiece(f)]
    } catch (e) {
      erreur = texteErreur(e)
    } finally {
      lecture = false
    }
  }

  async function envoyer() {
    if (!conv || requete || lecture) return
    const texte = saisie.trim()
    if (!texte && !pieces.length) return
    const direct = modeImage && ia.imagesPretes && !svgMode
    if (svgMode && !pieces.some((p) => p.genre === 'image')) return void (erreur = 'Joins l’image à vectoriser (trombone, glisser-déposer ou Ctrl+V).')
    if (direct && !texte) return void (erreur = 'Décris l’image à créer ou la retouche à faire.')
    if (!direct && !conv.modele) return void (erreur = 'Choisis d’abord un modèle de texte.')
    const message: Message = { role: 'user', texte, ...(pieces.length ? { pieces } : {}), ...(direct ? { image: true } : {}) }
    const proj = projecteur(conv)
    if (!direct && !proj && contientImages({ ...conv, messages: [...conv.messages, message] })) return void (erreur = 'Ce modèle ne lit pas les images : télécharge ou choisis son projecteur (fichier mmproj) dans les réglages de la discussion.')
    erreur = ''
    if (!conv.messages.length) conv.titre = titreDepuis(texte || pieces[0].nom)
    conv.messages.push(message)
    saisie = ''
    pieces = []
    void enBas(true)
    if (!id) router.remplacer(hrefs.space(ESPACE_IA, `c-${conv.id}`))
    const envoi = ia.envoyer(conv, proj, direct)
    await tick()
    void enBas(true)
    await envoi.catch((e) => (erreur = texteErreur(e)))
    champ?.focus()
  }

  async function relancer() {
    if (!conv || requete) return
    const i = conv.messages.findLastIndex((m) => m.role === 'user')
    if (i < 0) return
    const dernier = conv.messages[i]
    conv.messages.splice(i)
    saisie = dernier.texte
    pieces = dernier.pieces ?? []
    modeImage = !!dernier.image
    await envoyer()
  }

  async function retoucher(nom: string) {
    erreur = ''
    try {
      pieces = [...pieces, { nom: `${nom}.png`, genre: 'image', contenu: await ia.dataUrlImage(nom) }]
      champ?.focus()
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      void envoyer()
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
    void ia.enregistrerIndex({ ...ia.index, modele: fichier })
    void enregistrerReglages()
  }

  const copier = (texte: string) => navigator.clipboard.writeText(texte).catch((e) => (erreur = texteErreur(e)))
  function reglerContexte() {
    panneau = true
    void tick().then(() => document.getElementById('ia-ctx')?.focus())
  }
  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
</script>

{#snippet listeSources(liste: Source[])}
  <ol class="ia-liens">
    {#each liste as x (x.numero)}
      <li><a href={x.url} target="_blank" rel="noopener noreferrer"><span class="ia-cite">{x.numero}</span><span class="v-ell ia-lien-titre">{x.titre}</span><span class="v-note">{x.site}</span></a></li>
    {/each}
  </ol>
{/snippet}

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t ia-titre"><h1 class="v-ell">{conv?.titre ?? 'Discussion'}</h1><Etiquette icone="cadenas" titre="Rien ne quitte cet appareil">sur cet appareil</Etiquette></div>
  <div class="main-head-actions">
    {#if actuel}
      <button type="button" class="ia-etat-modele" class:plein={(remplissage ?? 0) >= 90} onclick={reglerContexte} title="Régler la taille du contexte">
        <span class="v-ell">{nomLisible(actuel.fichier)}</span>{#if charge}<span>{nombre(charge.vitesse)} tok/s</span>{/if}<span><b>Contexte</b> {contexteUtilise ?? (total ? kilo(total) : 'auto')}</span>
      </button>
    {/if}
    <BoutonIcone icone="panneau" label="Modèle et réglages" class="ia-bascule" actif={panneau} onclick={() => (panneau = !panneau)} disabled={!conv} />
  </div>
</header>

<div class="ia-atelier">
<section class="ia-centre">
{#if !ia.etat?.texte.installe}
  <IaMoteur genre="texte" />
{:else if !modeles.length}
  <EtatVide icone="etincelle" titre="Aucun modèle de texte">
    Télécharge un modèle GGUF depuis Hugging Face{platform.ia?.importer ? ' ou importe un fichier déjà présent sur cet appareil' : ''}.
    {#snippet action()}<Bouton onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Ajouter un modèle</Bouton>{/snippet}
  </EtatVide>
{:else if conv}
  <div class="ia-fil" bind:this={fil}>
    <div class="ia-colonne">
      {#if !conv.messages.length}
        {#if svgMode}
          <EtatVide icone="image" titre="Vectorisation en SVG" texte="Joins une image : le modèle la redessine en SVG, un dessin vectoriel modifiable. Une image complexe peut demander plusieurs minutes. Tout reste sur cet appareil." />
        {:else}
          <EtatVide icone="etincelle" titre="Nouvelle discussion" texte="Pose une question ou joins des fichiers (images, PDF, Word, texte, code). Tout reste sur cet appareil." />
        {/if}
      {/if}
      {#each conv.messages as m, i (i)}
        {#if i === conv.resume?.jusque && conv.socle !== false && !svgMode}<p class="v-note">Les messages au-dessus sont résumés pour le modèle, afin de tenir dans le contexte.</p>{/if}
        <article class="ia-msg {m.role}">
          <span class="ia-avatar" aria-hidden="true"><Icon name={m.role === 'user' ? 'perso' : 'etincelle'} size={14} /></span>
          <div class="ia-corps">
            <span class="plbls-sr-only">{m.role === 'user' ? 'Toi' : 'Modèle'}</span>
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
                {#if svg}<IaSvg {svg} oncopier={copier} />
                {:else if requete && i === conv.messages.length - 1}<span class="v-note">Vectorisation en cours : {Math.round(m.texte.length / 1024)} Ko de SVG…</span>
                {:else}<span class="v-note">SVG incomplet : la réponse s’est arrêtée avant la fin. Augmente la taille du contexte et régénère.</span>{/if}
              {:else if m.texte}<div class="ia-texte ia-md">{@html renderDocument(cite.texte)}</div>{/if}
              {#if cite.citees.length}<div class="ia-sources"><span class="v-note">Sources</span>{@render listeSources(cite.citees)}</div>{/if}
              {#if m.images?.length}
                <div class="ia-images-msg">
                  {#each m.images as img (img.nom)}
                    <div class="ia-image-msg"><IaImageCoffre nom={img.nom} alt={img.invite} /><span class="v-note v-ell ia-legende" title={img.invite}>{img.invite}</span><Bouton variante="discret" compact icone="crayon" onclick={() => retoucher(img.nom)}>Modifier</Bouton></div>
                  {/each}
                </div>
              {/if}
              {#if m.videos?.length}
                <div class="ia-images-msg">
                  {#each m.videos as v (v.nom)}
                    <div class="ia-image-msg"><IaVideoCoffre nom={v.nom} format={v.format} /><span class="v-note v-ell ia-legende" title={v.invite}>{v.invite}</span></div>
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
                {:else if !m.texte}<span class="v-note">Réflexion en cours…</span>{/if}
              {/if}
            {:else}
              <p class="ia-texte">{#if m.image}<Icon name="image" size={14} /> {/if}{m.texte}</p>
            {/if}
            {#if m.erreur}<Alerte ton="danger">{m.erreur}</Alerte>{/if}
            {#if m.role === 'assistant' && !(requete && i === conv.messages.length - 1)}
              <div class="ia-actions">
                {#if m.texte}<Bouton variante="discret" compact icone="copie" onclick={() => copier(m.texte)}>Copier</Bouton>{/if}
                {#if i === conv.messages.length - 1}<Bouton variante="discret" compact icone="actualise" onclick={relancer}>Régénérer</Bouton>{/if}
                {#if m.vitesse}<span class="v-note ia-vitesse" title="Vitesse de génération de cette réponse">{nombre(m.vitesse)} jetons/s · {nombre(tempsParJeton(m.vitesse) ?? 0)} ms/jeton</span>{/if}
              </div>
            {/if}
          </div>
        </article>
      {/each}
    </div>
  </div>

  <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void envoyer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); void ajouter(e.dataTransfer?.files) }}>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    {#if lignes.length || contexteUtilise}
      <p class="ia-ressources" aria-label="Ressources du moteur">{#if contexteUtilise}<span class:ia-deborde={(remplissage ?? 0) >= 90} title="Jetons de la discussion dans le contexte du modèle"><b>Contexte</b> {contexteUtilise}</span>{/if}{#each lignes as l (l.nom)}<span><b>{l.nom}</b> {l.valeur}</span>{/each}{#if deborde}<span class="ia-deborde">Le modèle déborde de la mémoire : il lit le disque</span>{/if}</p>
    {/if}
    <div class="ia-boite">
      {#if pieces.length}
        <ul class="ia-pieces">
          {#each pieces as p, i (i)}
            <li class="v-chip">{#if p.genre === 'image'}<img src={p.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{p.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {p.nom}" onclick={() => (pieces = pieces.filter((_, j) => j !== i))} /></li>
          {/each}
        </ul>
      {/if}
      <div class="ia-saisie-ligne">
        <label class="v-ib ia-joindre" title="Joindre des fichiers">
          <Icon name="trombone" size={18} /><span class="plbls-sr-only">Joindre des fichiers</span>
          <input type="file" multiple hidden onchange={(e) => { void ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
        </label>
        {#if choixOutils.length}<BoutonIcone icone="curseurs" label="Outils du modèle : {choixOutils.filter((o) => outilActif(o.cle)).length} sur {choixOutils.length}" bind:element={boutonOutils} onclick={menuOutils} />{/if}
        {#if ia.imagesPretes && !svgMode}<BoutonIcone icone="image" label={modeImage ? 'Revenir à la discussion' : 'Créer une image sans passer par le modèle de texte'} actif={modeImage} onclick={() => (modeImage = !modeImage)} />{/if}
        <textarea class="grow" rows="1" placeholder={svgMode ? 'Joins l’image à vectoriser (trombone ou Ctrl+V), puis Entrée' : modeImage && ia.imagesPretes ? 'Décris l’image à créer, ou la retouche des images jointes' : 'Écris ton message (Maj+Entrée : nouvelle ligne)'} aria-label="Message" bind:value={saisie} bind:this={champ} onkeydown={clavier} onpaste={(e) => { const f = [...(e.clipboardData?.files ?? [])]; if (f.length) { e.preventDefault(); void ajouter(f) } }}></textarea>
        {#if requete}
          <BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => conv && ia.arreterConversation(conv.id)} />
        {:else}
          <BoutonIcone type="submit" icone="envoi" label="Envoyer" class="ia-envoi" disabled={lecture || (!saisie.trim() && !pieces.length)} />
        {/if}
      </div>
    </div>
  </form>
{/if}
</section>

{#if conv && modeles.length && ia.etat?.texte.installe}
  <aside class="ia-panneau" class:ouvert={panneau} aria-label="Modèle et réglages">
    <section>
      <div class="ia-ligne"><h2>Modèle</h2><BoutonIcone icone="x" taille="sm" label="Fermer le panneau" class="ia-fermer" onclick={() => (panneau = false)} /></div>
      <select class="plbls-input plbls-select" aria-label="Modèle" value={conv.modele} onchange={(e) => choisirModele(e.currentTarget.value)} disabled={!!requete}>
        {#if !actuel}<option value="">Choisir un modèle</option>{/if}
        {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
      </select>
      {#if actuel}
        <p class="ia-detail">{[quantification(actuel.fichier), taille(actuel.taille), projecteur(conv) ? 'lit les images' : null].filter(Boolean).join(' · ')}</p>
        {#if svgMode}<p class="ia-detail">Mode SVG : température 0 à 0,3, contexte 32 k conseillé.{projecteur(conv) ? '' : ' Fichier mmproj requis.'}</p>{/if}
      {/if}
    </section>
    {#if !svgMode}
    <section>
      <h2>Socle</h2>
      <Interrupteur checked={conv.socle !== false} onchange={(coche) => { if (conv) { conv.socle = coche; void enregistrerReglages() } }}>Aider les petits modèles</Interrupteur>
      <span class="v-note">Consigne de base (date, langue, style), appels d’outils écrits en texte réparés, réponse vide relancée, répétition ou réflexion interminable coupée, anciens messages résumés quand le contexte se remplit.</span>
    </section>
    {/if}
    <section>
      <h2><label for="ia-ctx">Contexte</label></h2>
      <select id="ia-ctx" class="plbls-input plbls-select" bind:value={conv.contexte} onchange={enregistrerReglages}>
        {#each CONTEXTES as c (c)}
          {@const octets = c === null ? null : kv(c)}
          <option value={c} disabled={c !== null && !!memoire?.gabarit.contexte_max && c > memoire.gabarit.contexte_max}>{c === null ? (contexteModele ? `Celui du modèle (${kilo(contexteModele)})` : 'Automatique') : `${kilo(c)}${octets != null ? ` · ${taille(octets)}` : ''}`}</option>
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
      <h2>Discussion</h2>
      <input class="plbls-input" aria-label="Titre" bind:value={conv.titre} maxlength="120" onchange={enregistrerReglages} />
      <textarea class="plbls-input plbls-textarea" aria-label="Prompt système" rows="3" bind:value={conv.systeme} onchange={enregistrerReglages} placeholder="Prompt système : réponds en français, de façon concise…"></textarea>
      <label class="ia-ligne" for="ia-temp"><span>Température</span><span>{nombre(conv.temperature)}</span></label>
      <input id="ia-temp" type="range" min="0" max="2" step="0.1" bind:value={conv.temperature} onchange={enregistrerReglages} />
      {#if projecteurs.length && !estStrata(conv.modele)}
        <select class="plbls-input plbls-select" aria-label="Lecture des images (projecteur)" bind:value={conv.projecteur} onchange={enregistrerReglages}>
          <option value={null}>Images : {projecteurPar(conv.modele, ia.modeles) ? nomLisible(projecteurPar(conv.modele, ia.modeles) ?? '') : 'aucun projecteur'}</option>
          <option value="aucun">Images : non lues</option>
          {#each projecteurs as p (p.fichier)}<option value={p.fichier}>Images : {nomLisible(p.fichier)}</option>{/each}
        </select>
      {/if}
    </section>
    {#if actuel && !android && !estStrata(actuel.fichier)}<IaReglagesModele fichier={actuel.fichier} onerreur={(m) => (erreur = m)} />{/if}
  </aside>
{/if}
</div>

<style>
  .ia-ressources { margin: 0; display: flex; flex-wrap: wrap; gap: 4px 14px; font-family: var(--f-mono); font-size: 12px; color: var(--gris); font-variant-numeric: tabular-nums; }
  .ia-ressources b { font-weight: 600; color: var(--encre-2); }
  .ia-deborde { color: var(--attention); }
  .ia-etat-modele { display: inline-flex; align-items: center; gap: 10px; min-width: 0; max-width: 52ch; height: 32px; padding: 0 12px; border: 1px solid var(--trait); border-radius: var(--rayon-pilule); background: var(--surface); color: var(--gris); font-family: var(--f-mono); font-size: 12px; font-variant-numeric: tabular-nums; cursor: pointer; }
  .ia-etat-modele > span { white-space: nowrap; flex: none; }
  .ia-etat-modele > .v-ell { flex: 0 1 auto; min-width: 0; }
  .ia-etat-modele:hover { color: var(--noir); border-color: var(--noir); }
  .ia-etat-modele b { font-weight: 600; color: var(--noir); }
  .ia-etat-modele.plein, .ia-etat-modele.plein b { color: var(--attention); }
  @media (max-width: 1280px) { .ia-etat-modele .v-ell { display: none; } }
  .ia-budget { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; }
  .ia-budget .alerte { color: var(--attention); }
  .ia-budget .danger { color: var(--danger); }
  .ia-titre { display: flex; align-items: center; gap: var(--espace-3); min-width: 0; }
  .ia-fil { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-6) var(--espace-4); }
  .ia-colonne { max-width: 720px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--espace-6); }
  .ia-msg { display: flex; gap: 14px; }
  .ia-avatar { flex: none; width: 28px; height: 28px; border-radius: var(--r-s); display: grid; place-items: center; background: var(--papier-3); color: var(--encre-2); }
  .ia-msg.assistant .ia-avatar { background: var(--rose); color: var(--rose-texte); }
  .ia-corps { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 10px; padding-top: 3px; }
  .ia-texte { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .ia-msg.assistant .ia-texte { white-space: normal; }
  .ia-msg.assistant .ia-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .ia-reflexion { border-left: 2px solid var(--trait-fort); padding-left: 12px; color: var(--gris); font-size: 13.5px; }
  .ia-reflexion summary { cursor: pointer; }
  .ia-sources { display: flex; flex-direction: column; gap: 4px; }
  .ia-liens { list-style: none; margin: 6px 0 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .ia-liens a { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 4px 6px; border-radius: var(--r-s); color: inherit; text-decoration: none; }
  .ia-liens a:hover { background: var(--papier-2); }
  .ia-lien-titre { min-width: 0; flex: 0 1 auto; }
  .ia-liens .v-note { flex: none; }
  .ia-msg :global(.ia-cite), .ia-cite { display: inline-flex; align-items: center; justify-content: center; flex: none; min-width: 18px; height: 18px; padding: 0 4px; border-radius: 9px; background: var(--papier-3); color: var(--encre-2); font-size: 11px; font-weight: 600; line-height: 1; text-decoration: none; vertical-align: 2px; }
  .ia-msg :global(a.ia-cite:hover) { background: var(--trait-fort); }
  .ia-reflexion p { white-space: pre-wrap; margin: 6px 0 0; }
  .ia-images-msg { display: flex; flex-wrap: wrap; gap: 12px; }
  .ia-image-msg { margin: 0; display: flex; flex-direction: column; gap: 4px; width: min(320px, 100%); align-items: flex-start; }
  .ia-legende { max-width: 100%; }
  .ia-creation { display: flex; flex-direction: column; gap: 6px; max-width: 320px; }
  .ia-vitesse { align-self: center; margin-left: 8px; }
  .ia-actions { display: flex; gap: 4px; margin-left: -8px; color: var(--gris); }
</style>
