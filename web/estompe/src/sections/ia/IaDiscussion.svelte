<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, Etiquette, EtatVide, Icon, Progression, confirmer } from '@plbls/ui-svelte'
  import { renderMarkdown } from '../../lib/markdown'
  import { platform } from '../../lib/platform'
  import { hrefs, router } from '../../lib/route.svelte'
  import { CONTEXTES, ESPACE_IA, contientImages, nomLisible, nouvelId, nouvelleConversation, projecteurPar, quantification, taille, titreDepuis, type Conversation, type Message, type Piece, type Stats } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { lirePiece } from './fichiers'
  import IaMoteur from './IaMoteur.svelte'

  let { id, onmenu }: { id?: string; onmenu: () => void } = $props()

  let conv = $state<Conversation | null>(null)
  let saisie = $state('')
  let pieces = $state<Piece[]>([])
  let erreur = $state('')
  let requete = $state<string | null>(null)
  let panneau = $state(false)
  let stats = $state<{ modele: string; valeurs: Stats } | null>(null)
  let lecture = $state(false)
  let fil = $state<HTMLElement>()
  let champ = $state<HTMLTextAreaElement>()

  const modeles = $derived(ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur))
  const projecteurs = $derived(ia.modeles.filter((m) => m.projecteur))
  const actuel = $derived(modeles.find((m) => m.fichier === conv?.modele))
  const charge = $derived(stats && stats.modele === conv?.modele ? stats.valeurs : null)
  const materiel = platform.id() === 'android' ? 'sur le processeur' : 'sur la carte graphique (Vulkan) si possible'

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
      const modele = avant.modele
      await ia.discuter(avant, requete, proj, (m) => {
        if (m.genre === 'stats') return void (stats = { modele, valeurs: JSON.parse(m.texte) as Stats })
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

  async function enregistrerReglages() {
    if (conv?.messages.length) await ia.enregistrerConversation($state.snapshot(conv) as Conversation).catch((e) => (erreur = texteErreur(e)))
  }

  function choisirModele(fichier: string) {
    if (!conv) return
    conv.modele = fichier
    void ia.enregistrerIndex({ ...ia.index, modele: fichier })
    void enregistrerReglages()
  }

  const copier = (texte: string) => navigator.clipboard.writeText(texte).catch((e) => (erreur = texteErreur(e)))
  const nombre = (n: number) => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t ia-titre"><h1 class="v-ell">{conv?.titre ?? 'Discussion'}</h1><Etiquette icone="cadenas" titre="Rien ne quitte cet appareil">sur cet appareil</Etiquette></div>
  <div class="main-head-actions">
    {#if conv?.messages.length}<BoutonIcone icone="corbeille" label="Supprimer la discussion" onclick={supprimer} />{/if}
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
        <EtatVide icone="etincelle" titre="Nouvelle discussion" texte="Pose une question ou joins des fichiers (images, PDF, Word, texte, code). Tout reste sur cet appareil." />
      {/if}
      {#each conv.messages as m, i (i)}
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
              {#if m.texte}<div class="ia-texte">{@html renderMarkdown(m.texte)}</div>{:else if requete && i === conv.messages.length - 1 && !m.erreur}<span class="v-note">Réflexion en cours…</span>{/if}
            {:else}
              <p class="ia-texte">{m.texte}</p>
            {/if}
            {#if m.erreur}<Alerte ton="danger">{m.erreur}</Alerte>{/if}
            {#if m.role === 'assistant' && !(requete && i === conv.messages.length - 1)}
              <div class="ia-actions">
                {#if m.texte}<Bouton variante="discret" compact icone="copie" onclick={() => copier(m.texte)}>Copier</Bouton>{/if}
                {#if i === conv.messages.length - 1}<Bouton variante="discret" compact icone="actualise" onclick={relancer}>Régénérer</Bouton>{/if}
              </div>
            {/if}
          </div>
        </article>
      {/each}
    </div>
  </div>

  <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); void envoyer() }} ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); void ajouter(e.dataTransfer?.files) }}>
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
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
        <textarea class="grow" rows="1" placeholder="Écris ton message (Maj+Entrée : nouvelle ligne)" aria-label="Message" bind:value={saisie} bind:this={champ} onkeydown={clavier}></textarea>
        {#if requete}
          <BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => requete && ia.annuler(requete)} />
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
      {/if}
      <p class="ia-etat"><span class="ia-point" class:pret={!!charge}></span>{charge ? `Chargé ${materiel}` : requete ? 'Chargement…' : 'Se charge au premier message'}</p>
    </section>
    {#if charge}
      <section>
        <h2>Ressources</h2>
        {#if charge.contexte}
          <div class="ia-ligne"><span>Contexte</span><span>{nombre(charge.utilise)} / {nombre(charge.contexte)}</span></div>
          <Progression label="Contexte utilisé" valeur={charge.utilise} max={charge.contexte} seuilDanger={0.9} />
        {/if}
        <div class="ia-ligne"><span>Vitesse</span><span>{nombre(charge.vitesse)} jetons/s</span></div>
      </section>
    {/if}
    <section>
      <h2>Réglages de la discussion</h2>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-titre">Titre</label>
        <input id="ia-titre" class="plbls-input" bind:value={conv.titre} maxlength="120" onchange={enregistrerReglages} />
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label ia-ligne" for="ia-temp"><span>Température</span><span>{nombre(conv.temperature)}</span></label>
        <input id="ia-temp" type="range" min="0" max="2" step="0.1" bind:value={conv.temperature} onchange={enregistrerReglages} />
        <span class="v-note">Basse : stable et factuelle. Haute : plus créative.</span>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-systeme">Prompt système</label>
        <textarea id="ia-systeme" class="plbls-input plbls-textarea" rows="4" bind:value={conv.systeme} onchange={enregistrerReglages} placeholder="Par exemple : réponds en français, de façon concise."></textarea>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-ctx">Taille du contexte</label>
        <select id="ia-ctx" class="plbls-input plbls-select" bind:value={conv.contexte} onchange={enregistrerReglages}>
          {#each CONTEXTES as c (c)}<option value={c}>{c === null ? 'Automatique' : `${c.toLocaleString('fr-FR')} jetons`}</option>{/each}
        </select>
      </div>
      <div class="plbls-field">
        <label class="plbls-field__label" for="ia-proj">Lecture des images (projecteur)</label>
        <select id="ia-proj" class="plbls-input plbls-select" bind:value={conv.projecteur} onchange={enregistrerReglages}>
          <option value={null}>Automatique{projecteurPar(conv.modele, ia.modeles) ? ` : ${nomLisible(projecteurPar(conv.modele, ia.modeles) ?? '')}` : ' : aucun trouvé'}</option>
          <option value="aucun">Aucun</option>
          {#each projecteurs as p (p.fichier)}<option value={p.fichier}>{nomLisible(p.fichier)}</option>{/each}
        </select>
      </div>
    </section>
  </aside>
{/if}
</div>

<style>
  .ia-atelier { flex: 1; min-height: 0; display: flex; position: relative; }
  .ia-centre { flex: 1; min-width: 0; display: flex; flex-direction: column; }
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
  .ia-reflexion p { white-space: pre-wrap; margin: 6px 0 0; }
  .ia-actions { display: flex; gap: 4px; margin-left: -8px; color: var(--gris); }
  .ia-pieces { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; padding: 0; list-style: none; }
  .ia-pieces li { display: inline-flex; align-items: center; gap: 6px; max-width: 260px; }
  .ia-pieces img { width: 28px; height: 28px; object-fit: cover; border-radius: var(--r-xs); }
  .ia-saisie { display: flex; flex-direction: column; gap: 8px; width: 100%; max-width: calc(720px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; padding: 0 var(--espace-4) var(--espace-4); }
  .ia-boite { display: flex; flex-direction: column; gap: 8px; padding: 8px; border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); }
  .ia-boite:focus-within { border-color: var(--trait-fort); }
  .ia-saisie-ligne { display: flex; gap: 8px; align-items: flex-end; }
  .ia-saisie textarea { min-height: 40px; max-height: 40vh; field-sizing: content; resize: none; border: 0; outline: 0; background: transparent; color: var(--encre); font: inherit; padding: 9px 4px; box-sizing: border-box; }
  .ia-joindre { cursor: pointer; width: 40px; height: 40px; border-radius: 999px; }
  .ia-saisie :global(.ia-envoi) { width: 40px; height: 40px; border-radius: 999px; background: var(--rose-fonce); color: var(--papier); }
  .ia-saisie :global(.ia-envoi:disabled) { background: var(--papier-3); color: var(--gris); }
  .ia-panneau { flex: none; width: 300px; box-sizing: border-box; overflow-y: auto; padding: var(--espace-4) var(--espace-4) var(--espace-6); display: flex; flex-direction: column; gap: var(--espace-6); border-left: 1px solid var(--trait); background: var(--surface); font-size: 13.5px; }
  .ia-panneau section { display: flex; flex-direction: column; gap: 10px; }
  .ia-panneau h2 { margin: 0; font-size: 12px; font-weight: 600; color: var(--gris); }
  .ia-panneau input[type='range'] { width: 100%; accent-color: var(--rose-fonce); }
  .ia-detail { margin: 0; color: var(--gris); }
  .ia-etat { margin: 0; display: flex; align-items: center; gap: 8px; color: var(--gris); }
  .ia-point { width: 8px; height: 8px; border-radius: 999px; background: var(--trait-fort); }
  .ia-point.pret { background: var(--rose-fonce); }
  .ia-ligne { display: flex; justify-content: space-between; gap: 8px; }
  .ia-ligne span + span { color: var(--gris); }
  .ia-panneau .ia-ligne { align-items: center; }
  .main-head-actions :global(.ia-bascule), .ia-panneau :global(.ia-fermer) { display: none; }
  @media (max-width: 1180px) {
    .main-head-actions :global(.ia-bascule), .ia-panneau :global(.ia-fermer) { display: inline-flex; }
    .ia-panneau { display: none; position: absolute; top: 0; right: 0; bottom: 0; z-index: 5; width: min(320px, 100%); box-shadow: var(--o3); }
    .ia-panneau.ouvert { display: flex; }
  }
</style>
