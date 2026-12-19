<script lang="ts">
  import { tick } from 'svelte'
  import { Alerte, Bouton, BoutonIcone, EtatVide, Icon, Interrupteur, Loader, Progression, Segments, menuFrom } from '@plbls/ui-svelte'
  import { renderMarkdown } from '../../lib/markdown'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA } from './ia'
  import { texteErreur } from './ia.svelte'
  import { HARNAIS, MISSIONS, MODELES_CLAUDE, cleModele, demandeMission, groupesModeles, nomProjet, resumeOutil, texteDuree, vitesse, type Harnais, type Mission } from './atelier'
  import { atelier, type Vive } from './atelier.svelte'
  import IaAtelierModeles from './IaAtelierModeles.svelte'
  import IaAtelierReglages from './IaAtelierReglages.svelte'

  let { id, securite = false, onmenu }: { id?: string; securite?: boolean; onmenu: () => void } = $props()

  let vive = $state<Vive | null>(null)
  let chargement = $state(true)
  let erreur = $state('')
  let saisie = $state('')
  let fil = $state<HTMLElement>()
  let champ = $state<HTMLTextAreaElement>()
  let reglages = $state(false)
  let collant = $state(true)
  let dossier = $state('')
  let harnais = $state<Harnais>('pi')
  let modele = $state('')
  let toutAutoriser = $state(false)
  let choixModeles = $state(false)
  let maintenant = $state(Date.now())
  let boutonProjet = $state<HTMLButtonElement>()
  let boutonModele = $state<HTMLButtonElement>()
  let mission = $state<Mission>('audit')
  let cible = $state('')
  let autorise = $state(false)

  const harnaisActif = $derived(vive?.session.harnais ?? harnais)
  const modeleActif = $derived(vive ? vive.session.modele : modele)
  const groupesPi = $derived(groupesModeles(atelier.locaux, [...atelier.modelesPi, ...(vive?.modeles ?? [])].filter((m, i, t) => t.findIndex((x) => cleModele(x) === cleModele(m)) === i)))
  const libelleModele = $derived(harnaisActif === 'claude' ? (MODELES_CLAUDE.find((o) => o.valeur === modeleActif)?.label ?? modeleActif) : !modeleActif ? 'Modèle par défaut de Pi' : (groupesPi.flatMap((g) => g.options).find((o) => o.valeur === modeleActif)?.label ?? modeleActif.slice(modeleActif.indexOf('/') + 1)))
  const enMission = $derived(securite && !id)
  const cibleMission = $derived(MISSIONS.find((m) => m.valeur === mission)?.cible ?? '')
  const missionPrete = $derived(!enMission || !cibleMission || (!!cible.trim() && autorise))
  const outilsManquants = $derived(atelier.outils.filter((o) => !o.installe))
  const pret = $derived(harnais === 'pi' ? !!atelier.etat?.pi : !!atelier.etat?.claude)
  const manque = $derived(!vive && atelier.etat ? (harnais === 'pi' && !atelier.etat.pi ? 'Pi n’est pas installé.' : harnais === 'claude' && !atelier.etat.claude ? 'Claude Code est introuvable sur cet ordinateur : installe-le, puis connecte-toi une fois avec la commande claude.' : '') : '')

  void atelier.charger().then(() => {
    dossier ||= atelier.index.projets[0] ?? ''
    modele = harnais === 'pi' ? atelier.index.modelePi : atelier.index.modeleClaude
  }, (e) => (erreur = texteErreur(e))).finally(() => (chargement = false))

  $effect(() => {
    if (securite && !atelier.outils.length) void atelier.chargerOutils().catch(() => {})
  })

  $effect(() => {
    const cible = id
    erreur = ''
    vive = null
    collant = true
    if (cible) void atelier.lire(cible).then((v) => { if (id === cible) vive = v; void enBas() }, (e) => (erreur = texteErreur(e)))
    else void tick().then(() => champ?.focus())
  })

  $effect(() => {
    const t = vive?.session.tours.at(-1)
    void t?.blocs.length
    void t?.blocs.at(-1)
    void (t?.blocs.at(-1) as { texte?: string } | undefined)?.texte
    void (t?.blocs.at(-1) as { sortie?: string } | undefined)?.sortie
    void vive?.occupe
    if (collant) void enBas()
  })

  $effect(() => {
    if (!vive?.occupe) return
    maintenant = Date.now()
    const minuterie = setInterval(() => (maintenant = Date.now()), 1000)
    return () => clearInterval(minuterie)
  })

  async function enBas() {
    await tick()
    if (fil) fil.scrollTop = fil.scrollHeight
  }

  function defilement() {
    if (fil) collant = fil.scrollHeight - fil.scrollTop - fil.clientHeight < 80
  }

  function changerHarnais(h: Harnais) {
    harnais = h
    modele = h === 'pi' ? atelier.index.modelePi : atelier.index.modeleClaude
  }

  async function ajouterProjet() {
    try {
      dossier = (await atelier.ajouterProjet()) ?? dossier
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  function menuProjet() {
    if (!boutonProjet) return
    const projets = atelier.index.projets
    const libelle = (p: string) => (projets.filter((x) => nomProjet(x) === nomProjet(p)).length > 1 ? `${nomProjet(p)} (${p})` : nomProjet(p))
    menuFrom(boutonProjet, [...projets.map((p) => ({ label: libelle(p), checked: p === dossier, run: () => (dossier = p) })), { label: 'Ajouter un dossier…', sep: projets.length > 0, run: () => void ajouterProjet() }], true)
  }

  function ouvrirModeles() {
    if (harnaisActif === 'pi') {
      choixModeles = true
      if (!atelier.modelesPi.length) void atelier.sonder()
    } else if (boutonModele) menuFrom(boutonModele, MODELES_CLAUDE.map((o) => ({ label: o.label, checked: o.valeur === modeleActif, run: () => choisirModele(o.valeur) })), true)
  }

  function choisirModele(valeur: string) {
    if (!vive || !id) {
      modele = valeur
      return
    }
    void atelier.choisirModele(id, valeur).catch((e) => (erreur = texteErreur(e)))
  }

  async function envoyer() {
    const texte = saisie.trim()
    if (!texte && !enMission) return
    erreur = ''
    if (id && vive) {
      saisie = ''
      collant = true
      void atelier.envoyer(id, texte)
      return
    }
    if (!dossier || !pret || !missionPrete) return
    try {
      const nouvel = await atelier.creer({ dossier, harnais, modele, toutAutoriser, texte: enMission ? demandeMission(mission, cible, texte) : texte, ...(enMission ? { mission } : {}) })
      saisie = ''
      router.go(hrefs.space(ESPACE_IA, `a-${nouvel}`))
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
</script>

<header class="main-head">
  <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
  <div class="main-head-t at-titre">
    <h1 class="v-ell">{vive?.session.titre ?? (securite ? 'Mission de sécurité' : 'Atelier')}</h1>
    {#if vive}<span class="v-note v-ell" title={vive.session.dossier}><Icon name="dossier" size={12} /> {nomProjet(vive.session.dossier)} · {HARNAIS.find((h) => h.valeur === vive?.session.harnais)?.libelle}</span>{/if}
  </div>
  <div class="main-head-actions">
    <BoutonIcone icone="reglages" label="Réglages de l’Atelier" actif={reglages} onclick={() => (reglages = !reglages)} />
  </div>
</header>

<div class="ia-atelier">
  <section class="ia-centre at-centre">
    {#if chargement}
      <div class="at-attente"><Loader /></div>
    {:else if atelier.etat && !atelier.etat.disponible}
      <EtatVide icone="commande" titre="Atelier indisponible" texte="L’Atelier lance Pi ou Claude Code sur cet ordinateur : il n’existe que dans l’application Windows." />
    {:else}
      <div class="at-fil" class:vide={!vive} bind:this={fil} onscroll={defilement}>
        {#if id && !vive}
          <div class="at-attente">{#if erreur}<Alerte ton="danger">{erreur}</Alerte>{:else}<Loader />{/if}</div>
        {:else if vive}
          <div class="at-colonne">
            {#each vive.session.tours as t, i (i)}
              {#if t.role === 'user'}
                <p class="at-demande">{t.blocs.map((b) => (b.genre === 'outil' ? '' : b.texte)).join('')}</p>
              {:else}
                <div class="at-reponse">
                  {#each t.blocs as b, j (j)}
                    {#if b.genre === 'texte'}
                      {#if b.texte}<div class="at-texte">{@html renderMarkdown(b.texte)}</div>{/if}
                    {:else if b.genre === 'reflexion'}
                      {#if b.texte}<details class="at-reflexion"><summary>Réflexion</summary><p>{b.texte}</p></details>{/if}
                    {:else if b.genre === 'outil'}
                      <details class="at-outil" class:erreur={b.erreur}>
                        <summary>
                          <span class="at-puce" class:actif={b.sortie === undefined && vive.occupe} class:ko={b.erreur}></span>
                          <strong>{b.nom || 'outil'}</strong><span class="at-arg v-ell">{resumeOutil(b)}</span>
                        </summary>
                        <pre>{b.entree}</pre>
                        {#if b.sortie !== undefined}<pre class="at-sortie">{b.sortie || '(aucune sortie)'}</pre>{/if}
                      </details>
                    {/if}
                  {/each}
                  {#if vive.occupe && i === vive.session.tours.length - 1}
                    <span class="at-travail" role="status"><span class="at-points" aria-hidden="true"><i></i><i></i><i></i></span><span class="at-brillant">{vive.ouverte ? 'Au travail' : 'Démarrage'}</span>{#if t.debut}<span class="at-chrono">{texteDuree(maintenant - t.debut)}</span>{/if}</span>
                  {:else if t.mesures?.duree !== undefined}
                    {@const v = vitesse(t.mesures)}
                    <span class="at-mesures" title="Durée de la réponse · vitesse de génération · jetons écrits">{texteDuree(t.mesures.duree)}{#if v} · {v.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} jetons/s{/if}{#if t.mesures.sortie} · {t.mesures.sortie.toLocaleString('fr-FR')} jetons{/if}</span>
                  {/if}
                  {#if t.erreur}<Alerte ton="danger"><span class="at-erreur">{t.erreur}</span></Alerte>{/if}
                </div>
              {/if}
            {/each}
          </div>
        {:else}
          {#if enMission}
          <div class="at-accueil">
            <h2>Quelle mission ?</h2>
            <p class="v-note">L’agent attaque seulement ce que tu déclares ici, sans rien détruire, et rend un rapport avec une fiche de reproduction pour chaque faille trouvée. Ses notes et preuves vont dans le dossier estompe-securite du projet.</p>
            <Segments label="Mission" valeur={mission} onchange={(m) => (mission = m)} options={MISSIONS.map((m) => ({ valeur: m.valeur, label: m.libelle }))} />
            {#if cibleMission}
              <label class="at-champ"><span class="v-note">Cibles autorisées</span><input class="plbls-input" type="text" spellcheck="false" placeholder={cibleMission} bind:value={cible} /></label>
              <Interrupteur bind:checked={autorise} classeTexte="v-note">J’ai l’autorisation de tester ces cibles</Interrupteur>
            {/if}
            {#if atelier.installationOutils}
              <Progression label="Installation des outils de sécurité" valeur={atelier.installationOutils.recu} max={atelier.installationOutils.total ?? 1} indetermine={!atelier.installationOutils.total || atelier.installationOutils.recu >= atelier.installationOutils.total} />
            {:else if outilsManquants.length}
              <Alerte ton="info">Outils absents : {outilsManquants.map((o) => o.nom).join(', ')}. L’agent fera sans, avec ce que l’ordinateur possède.{#snippet action()}<Bouton variante="lien" compact onclick={() => atelier.installerOutils().catch((e) => (erreur = texteErreur(e)))}>Installer</Bouton>{/snippet}</Alerte>
            {:else if atelier.outils.length}
              <p class="v-note">Outils prêts : {atelier.outils.map((o) => `${o.nom} ${o.version}`).join(', ')}.</p>
            {/if}
            {#if manque}<Alerte ton="info">{manque}{#snippet action()}{#if !atelier.etat?.pi}<Bouton variante="lien" compact onclick={() => (reglages = true)}>Installer Pi</Bouton>{/if}{/snippet}</Alerte>{/if}
          </div>
          {:else}
          <div class="at-accueil">
            <h2>Que fait-on ?</h2>
            <p class="v-note">Une session ouverte sur un dossier, avec Pi (modèles locaux ou en ligne) ou Claude Code. Appelle tes skills comme dans un terminal.</p>
            {#if manque}<Alerte ton="info">{manque}{#snippet action()}{#if !atelier.etat?.pi}<Bouton variante="lien" compact onclick={() => (reglages = true)}>Installer Pi</Bouton>{/if}{/snippet}</Alerte>{/if}
          </div>
          {/if}
        {/if}
      </div>

      {#if !collant && vive}<button class="at-bas" onclick={() => { collant = true; void enBas() }}><Icon name="bas" size={14} /> Aller en bas</button>{/if}

      {#if vive || !id}
        <form class="ia-saisie at-saisie" onsubmit={(e) => { e.preventDefault(); void envoyer() }}>
          {#if erreur && (vive || !id)}<Alerte ton="danger">{erreur}</Alerte>{/if}
          <div class="ia-boite at-boite">
            <textarea bind:this={champ} rows="2" aria-label="Message" placeholder={vive ? 'Écris ta demande ou appelle un skill…' : enMission ? 'Précise le périmètre, les comptes de test, ce qui est interdit… (facultatif)' : 'Décris ce que l’agent doit faire…'} bind:value={saisie} onkeydown={clavier}></textarea>
            <div class="at-outils">
              {#if !vive}
                <Bouton variante="contour" compact icone="dossier" bind:element={boutonProjet} onclick={menuProjet} title={dossier || undefined}><span class="at-libelle">{dossier ? nomProjet(dossier) : 'Choisir un projet'}</span><Icon name="chevron" size={14} /></Bouton>
                <Segments label="Moteur" valeur={harnais} onchange={changerHarnais} options={HARNAIS.map((h) => ({ valeur: h.valeur, label: h.libelle }))} />
              {/if}
              <Bouton variante="contour" compact icone="etincelle" bind:element={boutonModele} disabled={vive?.occupe} onclick={ouvrirModeles} title={libelleModele}><span class="at-libelle">{libelleModele}</span><Icon name="chevron" size={14} /></Bouton>
              {#if !vive && harnais === 'claude'}<Interrupteur bind:checked={toutAutoriser} classeTexte="v-note">Tout autoriser</Interrupteur>{/if}
              <span class="grow"></span>
              {#if vive?.occupe}<BoutonIcone icone="pause" label="Arrêter" class="ia-envoi" onclick={() => id && atelier.arreter(id).catch((e) => (erreur = texteErreur(e)))} />{/if}
              <BoutonIcone type="submit" icone="envoi" label={vive?.occupe ? 'Envoyer pendant la réponse' : 'Envoyer'} class="ia-envoi" disabled={(!saisie.trim() && !enMission) || (!vive && (!dossier || !pret || !missionPrete))} />
            </div>
          </div>
          {#if !vive && harnais === 'pi'}<span class="v-note at-aide">Pi lance les commandes et modifie les fichiers du projet sans demander.</span>{/if}
        </form>
      {/if}
    {/if}
  </section>
  {#if reglages}<IaAtelierReglages onfermer={() => (reglages = false)} />{/if}
</div>

{#if choixModeles}<IaAtelierModeles groupes={groupesPi} valeur={modeleActif} sondage={atelier.sondage.en} onchoisir={choisirModele} onactualiser={() => atelier.sonder()} onclose={() => (choixModeles = false)} />{/if}

<style>
  .at-titre { display: flex; flex-direction: column; min-width: 0; }
  .at-titre .v-note { display: inline-flex; align-items: center; gap: 4px; }
  .at-centre { position: relative; min-height: 0; }
  .at-attente { flex: 1; display: grid; place-items: center; padding: var(--espace-6); }
  .at-fil { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-6) var(--espace-4) var(--espace-4); }
  .at-fil.vide { display: flex; align-items: flex-end; justify-content: center; }
  .at-colonne { max-width: 760px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--espace-4); }
  .at-accueil { max-width: 720px; width: 100%; display: flex; flex-direction: column; gap: 8px; padding-bottom: var(--espace-4); }
  .at-accueil h2 { margin: 0; font-size: 26px; letter-spacing: -0.01em; }
  .at-accueil p { margin: 0; }
  .at-demande { align-self: flex-end; margin: 0; max-width: 85%; padding: 10px 14px; border-radius: var(--r-l); background: var(--papier-3); white-space: pre-wrap; overflow-wrap: anywhere; }
  .at-reponse { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .at-texte { overflow-wrap: anywhere; line-height: 1.55; }
  .at-texte :global(> :first-child) { margin-top: 0; }
  .at-texte :global(> :last-child) { margin-bottom: 0; }
  .at-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .at-reflexion { color: var(--gris); font-size: 13px; }
  .at-reflexion summary, .at-outil summary { cursor: pointer; list-style: none; }
  .at-reflexion summary::-webkit-details-marker, .at-outil summary::-webkit-details-marker { display: none; }
  .at-reflexion p { white-space: pre-wrap; margin: 6px 0 0; padding-left: 12px; border-left: 2px solid var(--trait-fort); }
  .at-outil { font-size: 12.5px; border-radius: var(--r-s); }
  .at-outil[open] { background: var(--surface); border: 1px solid var(--trait); }
  .at-outil summary { display: flex; align-items: center; gap: 8px; padding: 3px 8px; min-width: 0; border-radius: var(--r-s); color: var(--encre-2); }
  .at-outil summary:hover { background: var(--papier-2); }
  .at-arg { color: var(--gris); font-family: var(--mono, ui-monospace, monospace); min-width: 0; }
  .at-puce { flex: none; width: 6px; height: 6px; border-radius: 999px; background: var(--trait-fort); }
  .at-puce.actif { background: var(--rose-fonce); animation: at-pulse 1s ease-in-out infinite; }
  .at-puce.ko { background: var(--danger, #c0392b); }
  .at-outil pre { margin: 0; padding: 8px 10px; border-top: 1px solid var(--trait); max-height: 320px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; }
  .at-sortie { background: var(--papier-2); }
  .at-erreur { white-space: pre-wrap; overflow-wrap: anywhere; }
  .at-travail { display: inline-flex; align-items: center; gap: 8px; padding: 4px 2px; font-size: 13px; color: var(--gris); }
  .at-points { display: inline-flex; gap: 4px; }
  .at-points i { width: 6px; height: 6px; border-radius: 999px; background: var(--rose-fonce); animation: at-vague 1.1s ease-in-out infinite; }
  .at-points i:nth-child(2) { animation-delay: 0.15s; }
  .at-points i:nth-child(3) { animation-delay: 0.3s; }
  .at-brillant { background: linear-gradient(90deg, var(--gris) 0%, var(--gris) 38%, var(--rose-fonce) 50%, var(--gris) 62%, var(--gris) 100%); background-size: 250% 100%; -webkit-background-clip: text; background-clip: text; color: transparent; animation: at-reflet 2.2s linear infinite; }
  .at-chrono, .at-mesures { font-variant-numeric: tabular-nums; color: var(--gris); font-size: 12px; }
  .at-mesures { padding: 2px; }
  @keyframes at-pulse { 50% { opacity: 0.3; } }
  @keyframes at-vague { 0%, 60%, 100% { transform: translateY(0); opacity: 0.45; } 30% { transform: translateY(-4px); opacity: 1; } }
  @keyframes at-reflet { from { background-position: 100% 0; } to { background-position: -150% 0; } }
  @media (prefers-reduced-motion: reduce) { .at-puce.actif, .at-points i, .at-brillant { animation: none; } .at-brillant { color: var(--gris); background: none; } }
  .at-bas { position: absolute; left: 50%; bottom: 150px; transform: translateX(-50%); display: inline-flex; align-items: center; gap: 6px; padding: 6px 12px; border-radius: 999px; border: 1px solid var(--trait); background: var(--surface); box-shadow: var(--o2); font: inherit; font-size: 13px; cursor: pointer; }
  .at-saisie { max-width: calc(760px + 2 * var(--espace-4)); }
  .at-boite textarea { width: 100%; min-height: 52px; max-height: 40vh; field-sizing: content; resize: none; border: 0; outline: 0; background: transparent; color: var(--encre); font: inherit; padding: 6px 6px 0; box-sizing: border-box; }
  .at-outils { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .at-libelle { display: inline-block; max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; }
  .at-aide { text-align: center; }
  .at-champ { display: flex; flex-direction: column; gap: 4px; }
</style>
