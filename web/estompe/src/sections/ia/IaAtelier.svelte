<script lang="ts">
  import { tick } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, EtatVide, Icon, Interrupteur, Loader, Progression, Segments, octets } from '@plbls/ui-svelte'
  import { renderMarkdown } from '../../lib/markdown'
  import { hrefs, router } from '../../lib/route.svelte'
  import { CONTEXTES, ESPACE_IA, nomLisible } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { HARNAIS, nomProjet, resumeOutil, type Harnais } from './atelier'
  import { atelier, type Vive } from './atelier.svelte'

  let { id, onmenu }: { id?: string; onmenu: () => void } = $props()

  let vive = $state<Vive | null>(null)
  let chargement = $state(true)
  let erreur = $state('')
  let saisie = $state('')
  let fil = $state<HTMLElement>()
  let dossier = $state('')
  let harnais = $state<Harnais>('pi')
  let modele = $state('')
  let contexte = $state<number | null>(32768)
  let toutAutoriser = $state(false)

  const modelesLocaux = $derived(ia.modeles.filter((m) => m.genre === 'texte' && !m.projecteur))
  const pret = $derived(harnais === 'pi' ? !!atelier.etat?.pi : !!atelier.etat?.claude)

  void atelier.charger().then(() => (dossier ||= atelier.index.projets[0] ?? ''), (e) => (erreur = texteErreur(e))).finally(() => (chargement = false))

  $effect(() => {
    const cible = id
    erreur = ''
    vive = null
    if (cible) void atelier.lire(cible).then((v) => { if (id === cible) vive = v; void enBas() }, (e) => (erreur = texteErreur(e)))
  })

  $effect(() => {
    void vive?.session.tours.at(-1)?.blocs.length
    void enBas()
  })

  async function enBas() {
    await tick()
    if (fil && fil.scrollHeight - fil.scrollTop - fil.clientHeight < 200) fil.scrollTop = fil.scrollHeight
  }

  async function ajouterProjet() {
    try {
      const d = await atelier.ajouterProjet()
      if (d) dossier = d
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  async function installer() {
    erreur = ''
    await atelier.installer().catch((e) => (erreur = texteErreur(e)))
  }

  async function demarrer() {
    if (!saisie.trim() || !dossier || !pret) return
    erreur = ''
    try {
      const nouvel = await atelier.creer({ dossier, harnais, modele, contexte, toutAutoriser, texte: saisie })
      saisie = ''
      router.go(hrefs.space(ESPACE_IA, `a-${nouvel}`))
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function envoyer() {
    if (id && saisie.trim()) {
      void atelier.envoyer(id, saisie)
      saisie = ''
    } else if (!id) void demarrer()
  }

  function clavier(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      envoyer()
    }
  }

  const cleModele = (m: { provider: string; id: string }) => `${m.provider}/${m.id}`
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t at-titre">
    <h1 class="v-ell">{vive?.session.titre ?? 'Atelier'}</h1>
    {#if vive}<span class="v-note v-ell" title={vive.session.dossier}>{HARNAIS.find((h) => h.valeur === vive?.session.harnais)?.libelle} · {nomProjet(vive.session.dossier)}</span>{/if}
  </div>
  {#if vive && vive.session.harnais === 'pi' && vive.modeles.length}
    <div class="main-head-actions">
      <select class="plbls-input plbls-select at-modele" aria-label="Modèle de la session" value={vive.modele ? cleModele(vive.modele) : ''} disabled={vive.occupe} onchange={(e) => { const m = vive?.modeles.find((x) => cleModele(x) === e.currentTarget.value); if (m && id) void atelier.choisirModele(id, m).catch((err) => (erreur = texteErreur(err))) }}>
        {#if !vive.modele}<option value="">Modèle de Pi</option>{/if}
        {#each vive.modeles as m (cleModele(m))}<option value={cleModele(m)}>{m.name ?? m.id} · {m.provider}</option>{/each}
      </select>
    </div>
  {/if}
</header>

<div class="ia-atelier">
<section class="ia-centre">
{#if chargement}
  <div class="at-centre"><Loader /></div>
{:else if atelier.etat && !atelier.etat.disponible}
  <EtatVide icone="commande" titre="Atelier indisponible" texte="L’Atelier lance Pi ou Claude Code sur cet ordinateur : il n’existe que dans l’application Windows." />
{:else if id && !vive}
  <div class="at-centre">{#if erreur}<Alerte ton="danger">{erreur}</Alerte>{:else}<Loader />{/if}</div>
{:else if vive}
  <div class="ia-fil at-fil" bind:this={fil}>
    <div class="at-colonne">
      {#each vive.session.tours as t, i (i)}
        <article class="at-tour {t.role}">
          {#if t.role === 'user'}
            <p class="at-demande">{t.blocs.map((b) => (b.genre === 'outil' ? '' : b.texte)).join('')}</p>
          {:else}
            {#each t.blocs as b, j (j)}
              {#if b.genre === 'texte'}
                {#if b.texte}<div class="at-texte">{@html renderMarkdown(b.texte)}</div>{/if}
              {:else if b.genre === 'reflexion'}
                {#if b.texte}<details class="at-reflexion"><summary>Réflexion</summary><p>{b.texte}</p></details>{/if}
              {:else if b.genre === 'outil'}
                <details class="at-outil" class:erreur={b.erreur}>
                  <summary><Icon name="commande" size={14} /><strong>{b.nom || 'outil'}</strong><span class="v-ell">{resumeOutil(b)}</span>{#if b.sortie === undefined && vive.occupe}<span class="at-actif" title="En cours"></span>{/if}</summary>
                  <pre>{b.entree}</pre>
                  {#if b.sortie !== undefined}<pre class="at-sortie">{b.sortie || '(aucune sortie)'}</pre>{/if}
                </details>
              {/if}
            {/each}
            {#if vive.occupe && i === vive.session.tours.length - 1 && !t.blocs.length}<span class="v-note">{vive.ouverte ? 'Réflexion en cours…' : 'Démarrage…'}</span>{/if}
            {#if t.erreur}<Alerte ton="danger"><span class="at-erreur">{t.erreur}</span></Alerte>{/if}
          {/if}
        </article>
      {/each}
    </div>
  </div>
{:else}
  <div class="ia-fil at-fil">
    <div class="at-colonne at-nouvelle">
      <h2>Nouvelle session</h2>
      {#if atelier.etat && !atelier.etat.pi}
        <div class="at-carte">
          <p>Pi n’est pas installé. Estompe télécharge Node.js et Pi {atelier.etat.pi_version} dans ses propres dossiers, sans toucher au reste de l’ordinateur.</p>
          {#if atelier.installation}
            <Progression label="Installation de Pi" valeur={atelier.installation.recu} max={atelier.installation.total ?? 1} indetermine={!atelier.installation.total || atelier.installation.recu >= atelier.installation.total} />
            <span class="v-note">{atelier.installation.total && atelier.installation.recu < atelier.installation.total ? `Node.js : ${octets(atelier.installation.recu)} sur ${octets(atelier.installation.total)}` : 'Installation de Pi…'}</span>
          {:else}
            <Bouton icone="telecharge" onclick={installer}>Installer Pi</Bouton>
          {/if}
        </div>
      {/if}
      <div class="plbls-field">
        <label class="plbls-field__label" for="at-projet">Projet</label>
        <div class="at-ligne">
          <select id="at-projet" class="plbls-input plbls-select grow" bind:value={dossier}>
            {#if !atelier.index.projets.length}<option value="">Aucun projet</option>{/if}
            {#each atelier.index.projets as p (p)}<option value={p}>{nomProjet(p)} · {p}</option>{/each}
          </select>
          <Bouton variante="contour" icone="dossier" onclick={ajouterProjet}>Ajouter un dossier</Bouton>
        </div>
      </div>
      <div class="plbls-field">
        <span class="plbls-field__label">Moteur</span>
        <Segments label="Moteur" bind:valeur={harnais} options={HARNAIS.map((h) => ({ valeur: h.valeur, label: h.libelle }))} />
      </div>
      {#if harnais === 'pi'}
        <div class="plbls-field">
          <label class="plbls-field__label" for="at-modele">Modèle au démarrage</label>
          <select id="at-modele" class="plbls-input plbls-select" bind:value={modele}>
            <option value="">Celui configuré dans Pi (clé API, autre fournisseur…)</option>
            {#each modelesLocaux as m (m.fichier)}<option value={m.fichier}>{nomLisible(m.fichier)} (local)</option>{/each}
          </select>
          <span class="v-note">Un modèle local est servi par le moteur de l’IA locale. Les autres modèles de Pi restent au choix dans la session.</span>
        </div>
        {#if modele}
          <div class="plbls-field">
            <label class="plbls-field__label" for="at-ctx">Taille du contexte</label>
            <select id="at-ctx" class="plbls-input plbls-select" bind:value={contexte}>
              {#each CONTEXTES as c (c)}<option value={c}>{c === null ? 'Automatique' : `${c.toLocaleString('fr-FR')} jetons`}</option>{/each}
            </select>
            <span class="v-note">Un agent de code a besoin d’au moins 32 768 jetons.</span>
          </div>
        {/if}
      {:else}
        {#if atelier.etat?.claude}
          <p class="v-note">{atelier.etat.claude} : la session utilise la connexion de la commande claude (ton abonnement).</p>
        {:else}
          <Alerte ton="info">Claude Code est introuvable. Installe-le, puis connecte-toi une fois en lançant <code>claude</code> dans un terminal.</Alerte>
        {/if}
        <Interrupteur bind:checked={toutAutoriser}>Autoriser toutes les commandes sans demander</Interrupteur>
        <span class="v-note">Sans cette option, Claude Code peut modifier les fichiers du projet mais refuse les commandes qu’il n’est pas autorisé à lancer.</span>
      {/if}
      {#if harnais === 'pi'}<span class="v-note">Pi lance les commandes et modifie les fichiers du projet sans demander : choisis un dossier que tu lui confies.</span>{/if}
    </div>
  </div>
{/if}

{#if !chargement && atelier.etat?.disponible && (vive || !id)}
  <form class="ia-saisie" onsubmit={(e) => { e.preventDefault(); envoyer() }}>
    {#if erreur && (vive || !id)}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <div class="ia-boite">
      <div class="ia-saisie-ligne">
        <textarea class="grow" rows="1" aria-label="Message" placeholder={vive ? 'Écris ta demande ou appelle un skill (Maj+Entrée : nouvelle ligne)' : 'Que doit faire l’agent ? (Entrée pour démarrer)'} bind:value={saisie} onkeydown={clavier}></textarea>
        {#if vive?.occupe}
          <BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => id && atelier.arreter(id).catch((e) => (erreur = texteErreur(e)))} />
        {/if}
        <BoutonIcone type="submit" icone="envoi" label={vive?.occupe ? 'Envoyer pendant la réponse' : 'Envoyer'} class="ia-envoi" disabled={!saisie.trim() || (!vive && (!dossier || !pret))} />
      </div>
    </div>
  </form>
{/if}
</section>
</div>

<style>
  .at-titre { display: flex; flex-direction: column; min-width: 0; }
  .at-modele { max-width: 320px; }
  .at-centre { flex: 1; display: grid; place-items: center; padding: var(--espace-6); }
  .at-colonne { max-width: 820px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--espace-4); }
  .at-nouvelle { gap: var(--espace-4); }
  .at-nouvelle h2 { margin: 0; font-size: 18px; }
  .at-carte { display: flex; flex-direction: column; gap: 10px; padding: var(--espace-4); border: 1px solid var(--trait); border-radius: var(--r-l); background: var(--surface); }
  .at-carte p { margin: 0; }
  .at-ligne { display: flex; gap: 8px; align-items: center; }
  .at-tour { display: flex; flex-direction: column; gap: 8px; }
  .at-tour.user { align-items: flex-end; }
  .at-demande { margin: 0; max-width: 85%; padding: 10px 14px; border-radius: var(--r-l); background: var(--papier-3); white-space: pre-wrap; overflow-wrap: anywhere; }
  .at-texte { overflow-wrap: anywhere; }
  .at-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .at-reflexion { border-left: 2px solid var(--trait-fort); padding-left: 12px; color: var(--gris); font-size: 13.5px; }
  .at-reflexion summary, .at-outil summary { cursor: pointer; }
  .at-reflexion p { white-space: pre-wrap; margin: 6px 0 0; }
  .at-outil { border: 1px solid var(--trait); border-radius: var(--r-s); background: var(--surface); font-size: 13px; }
  .at-outil.erreur { border-color: var(--danger, var(--rose-fonce)); }
  .at-outil summary { display: flex; align-items: center; gap: 8px; padding: 6px 10px; min-width: 0; color: var(--encre-2); }
  .at-outil summary span.v-ell { color: var(--gris); font-family: var(--mono, monospace); }
  .at-outil pre { margin: 0; padding: 8px 10px; border-top: 1px solid var(--trait); max-height: 320px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; }
  .at-sortie { background: var(--papier-2); }
  .at-actif { flex: none; width: 7px; height: 7px; border-radius: 999px; background: var(--rose-fonce); margin-left: auto; }
  .at-erreur { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
