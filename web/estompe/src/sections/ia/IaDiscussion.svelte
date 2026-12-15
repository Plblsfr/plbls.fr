<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, EtatVide, Icon, Modal, confirmer } from '@plbls/ui-svelte'
  import { renderMarkdown } from '../../lib/markdown'
  import { hrefs, router } from '../../lib/route.svelte'
  import { CONTEXTES, ESPACE_IA, contientImages, nomLisible, nouvelId, nouvelleConversation, projecteurPar, titreDepuis, type Conversation, type Message, type Piece } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { lirePiece } from './fichiers'
  import IaMoteur from './IaMoteur.svelte'

  let { id, onmenu }: { id?: string; onmenu: () => void } = $props()

  let conv = $state<Conversation | null>(null)
  let saisie = $state('')
  let pieces = $state<Piece[]>([])
  let erreur = $state('')
  let requete = $state<string | null>(null)
  let reglages = $state(false)
  let lecture = $state(false)
  let fil = $state<HTMLElement>()
  let champ = $state<HTMLTextAreaElement>()

  const modeles = $derived(ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur))
  const projecteurs = $derived(ia.modeles.filter((m) => m.projecteur))

  const modeleParDefaut = () => (modeles.some((m) => m.fichier === ia.index.modele) ? ia.index.modele : (modeles[0]?.fichier ?? ''))

  function charger(cible: string | undefined) {
    if (conv && conv.id === cible) return
    erreur = ''
    if (!cible) {
      conv = nouvelleConversation(modeleParDefaut())
      return
    }
    conv = null
    void ia.lireConversation(cible).then((c) => {
      if (id === cible) conv = c ?? nouvelleConversation(modeleParDefaut())
    })
  }

  $effect(() => {
    const cible = id
    untrack(() => charger(cible))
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
    if (!conv.modele) return void (erreur = 'Choisis d’abord un modèle de texte.')
    const message: Message = { role: 'user', texte, ...(pieces.length ? { pieces } : {}) }
    const proj = projecteur(conv)
    if (!proj && contientImages({ ...conv, messages: [...conv.messages, message] })) return void (erreur = 'Ce modèle ne lit pas les images : télécharge ou choisis son projecteur (fichier mmproj) dans les réglages de la discussion.')
    erreur = ''
    if (!conv.messages.length) conv.titre = titreDepuis(texte || pieces[0].nom)
    const avant = $state.snapshot(conv) as Conversation
    avant.messages.push(message)
    conv.messages.push(message, { role: 'assistant', texte: '' })
    const reponse = conv.messages[conv.messages.length - 1]
    saisie = ''
    pieces = []
    requete = nouvelId()
    ia.activite()
    void enBas(true)
    if (!id) router.remplacer(hrefs.space(ESPACE_IA, `c-${conv.id}`))
    try {
      await ia.discuter(avant, requete, proj, (m) => {
        if (m.genre === 'texte') reponse.texte += m.texte
        else reponse.reflexion = (reponse.reflexion ?? '') + m.texte
        ia.activite()
        void enBas()
      })
    } catch (e) {
      reponse.erreur = texteErreur(e)
    } finally {
      requete = null
      conv.maj = Date.now()
      await ia.enregistrerConversation($state.snapshot(conv) as Conversation).catch((e) => (erreur = texteErreur(e)))
      champ?.focus()
    }
  }

  async function relancer() {
    if (!conv || requete) return
    const i = conv.messages.findLastIndex((m) => m.role === 'user')
    if (i < 0) return
    const dernier = conv.messages[i]
    conv.messages.splice(i)
    saisie = dernier.texte
    pieces = dernier.pieces ?? []
    await envoyer()
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      void envoyer()
    }
  }

  async function supprimer() {
    if (!conv) return
    if (!(await confirmer({ titre: 'Supprimer la discussion', message: `Supprimer définitivement « ${conv.titre} » ?`, action: 'Supprimer', destructif: true }))) return
    await ia.supprimerConversation(conv.id).catch((e) => (erreur = texteErreur(e)))
    router.go(hrefs.space(ESPACE_IA))
  }

  async function fermerReglages() {
    reglages = false
    if (conv?.messages.length) await ia.enregistrerConversation($state.snapshot(conv) as Conversation).catch((e) => (erreur = texteErreur(e)))
  }

  function choisirModele(fichier: string) {
    if (!conv) return
    conv.modele = fichier
    void ia.enregistrerIndex({ ...ia.index, modele: fichier })
  }
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t"><h1 class="v-ell">{conv?.titre ?? 'Discussion'}</h1></div>
  <div class="main-head-actions">
    {#if conv && modeles.length}
      <select class="plbls-input plbls-select ia-modele" aria-label="Modèle" value={conv.modele} onchange={(e) => choisirModele(e.currentTarget.value)} disabled={!!requete}>
        {#if !modeles.some((m) => m.fichier === conv?.modele)}<option value="">Choisir un modèle</option>{/if}
        {#each modeles as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)}</option>{/each}
      </select>
    {/if}
    <BoutonIcone icone="reglages" label="Réglages de la discussion" onclick={() => (reglages = true)} disabled={!conv} />
    {#if conv?.messages.length}<BoutonIcone icone="corbeille" label="Supprimer la discussion" onclick={supprimer} />{/if}
  </div>
</header>

{#if !ia.etat?.texte.installe}
  <IaMoteur genre="texte" />
{:else if !modeles.length}
  <EtatVide icone="etincelle" titre="Aucun modèle de texte">
    Télécharge un modèle GGUF depuis Hugging Face ou importe un fichier déjà présent sur cet appareil.
    {#snippet action()}<Bouton onclick={() => router.go(hrefs.space(ESPACE_IA, 'modeles'))}>Ajouter un modèle</Bouton>{/snippet}
  </EtatVide>
{:else if conv}
  <div class="ia-fil" bind:this={fil}>
    {#if !conv.messages.length}
      <EtatVide icone="etincelle" titre="Nouvelle discussion" texte="Pose une question ou joins des fichiers (images, PDF, Word, texte, code). Tout reste sur cet appareil." />
    {/if}
    {#each conv.messages as m, i (i)}
      <article class="ia-msg {m.role}">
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
          {#if m.texte}<div class="ia-texte">{@html renderMarkdown(m.texte)}</div>{:else if requete && i === conv.messages.length - 1 && !m.erreur}<span class="v-note">Réflexion en cours…</span>{/if}
        {:else}
          <p class="ia-texte">{m.texte}</p>
        {/if}
        {#if m.erreur}<Alerte ton="danger">{m.erreur}</Alerte>{/if}
      </article>
    {/each}
    {#if !requete && conv.messages.at(-1)?.role === 'assistant'}
      <div class="ia-relance"><Bouton variante="discret" compact icone="actualise" onclick={relancer}>Régénérer</Bouton></div>
    {/if}
  </div>

  <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void envoyer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); void ajouter(e.dataTransfer?.files) }}>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    {#if pieces.length}
      <ul class="ia-pieces">
        {#each pieces as p, i (i)}
          <li class="v-chip">{#if p.genre === 'image'}<img src={p.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{p.nom}</span><BoutonIcone icone="x" taille="sm" label="Retirer {p.nom}" onclick={() => (pieces = pieces.filter((_, j) => j !== i))} /></li>
        {/each}
      </ul>
    {/if}
    <div class="ia-saisie-ligne">
      <label class="plbls-button plbls-button--compact plbls-button--contour ia-joindre" title="Joindre des fichiers">
        <Icon name="trombone" size={18} /><span class="plbls-sr-only">Joindre des fichiers</span>
        <input type="file" multiple hidden onchange={(e) => { void ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
      </label>
      <textarea class="plbls-input plbls-textarea grow" rows="2" placeholder="Écris ton message (Maj+Entrée : nouvelle ligne)" aria-label="Message" bind:value={saisie} bind:this={champ} onkeydown={clavier}></textarea>
      {#if requete}
        <Bouton variante="contour" onclick={() => requete && ia.annuler(requete)}>Arrêter</Bouton>
      {:else}
        <Bouton type="submit" occupe={lecture} disabled={!saisie.trim() && !pieces.length}><Icon name="envoi" size={16} />Envoyer</Bouton>
      {/if}
    </div>
  </form>
{/if}

{#if reglages && conv}
  <Modal title="Réglages de la discussion" onclose={fermerReglages}>
    <div class="ia-reglages">
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-titre">Titre</label>
        <input id="ia-titre" class="plbls-input" bind:value={conv.titre} maxlength="120" />
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-systeme">Instructions pour le modèle (prompt système)</label>
        <textarea id="ia-systeme" class="plbls-input plbls-textarea" rows="4" bind:value={conv.systeme} placeholder="Par exemple : réponds en français, de façon concise."></textarea>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-temp">Température : {conv.temperature.toLocaleString('fr-FR')}</label>
        <input id="ia-temp" type="range" min="0" max="2" step="0.1" bind:value={conv.temperature} />
        <span class="v-note">Basse : réponses stables et factuelles. Haute : plus créatives.</span>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-ctx">Taille du contexte</label>
        <select id="ia-ctx" class="plbls-input plbls-select" bind:value={conv.contexte}>
          {#each CONTEXTES as c (c)}<option value={c}>{c === null ? 'Automatique (selon la mémoire)' : `${c.toLocaleString('fr-FR')} jetons`}</option>{/each}
        </select>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-proj">Lecture des images (projecteur)</label>
        <select id="ia-proj" class="plbls-input plbls-select" bind:value={conv.projecteur}>
          <option value={null}>Automatique{projecteurPar(conv.modele, ia.modeles) ? ` : ${nomLisible(projecteurPar(conv.modele, ia.modeles) ?? '')}` : ' : aucun trouvé'}</option>
          <option value="aucun">Aucun</option>
          {#each projecteurs as p (p.fichier)}<option value={p.fichier}>{nomLisible(p.fichier)}</option>{/each}
        </select>
      </div>
    </div>
    {#snippet pied()}<Bouton onclick={fermerReglages}>Fermer</Bouton>{/snippet}
  </Modal>
{/if}

<style>
  .ia-modele { width: auto; max-width: min(320px, 40vw); height: 34px; }
  .ia-fil { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-4); display: flex; flex-direction: column; gap: var(--espace-3); }
  .ia-msg { max-width: min(820px, 100%); display: flex; flex-direction: column; gap: 8px; }
  .ia-msg.user { align-self: flex-end; padding: 10px 14px; border-radius: var(--r-l); background: var(--papier-2); }
  .ia-msg.assistant { align-self: flex-start; }
  .ia-texte { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .ia-msg.assistant .ia-texte { white-space: normal; }
  .ia-msg.assistant .ia-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .ia-reflexion { color: var(--gris); font-size: 13.5px; }
  .ia-reflexion p { white-space: pre-wrap; margin: 6px 0 0; }
  .ia-pieces { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .ia-pieces li { display: inline-flex; align-items: center; gap: 6px; max-width: 260px; }
  .ia-pieces img { width: 28px; height: 28px; object-fit: cover; border-radius: var(--r-xs); }
  .ia-relance { display: flex; }
  .ia-saisie { display: flex; flex-direction: column; gap: 8px; padding: var(--espace-3) var(--espace-4) var(--espace-4); border-top: 1px solid var(--trait); }
  .ia-saisie-ligne { display: flex; gap: 8px; align-items: flex-end; }
  .ia-saisie textarea { resize: none; max-height: 40vh; field-sizing: content; }
  .ia-joindre { cursor: pointer; }
  .ia-reglages { display: flex; flex-direction: column; gap: var(--espace-3); }
</style>
