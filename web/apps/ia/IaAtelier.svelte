<script lang="ts">
  import { tick } from 'svelte'
  import { Alerte, Attente, Bouton, BoutonIcone, EtatVide, Icon, Interrupteur, Segments, menuFrom } from '@plbls/ui-svelte'
  import { renderDocument } from '../estompe/lib/markdown'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { hrefs, router } from '../../socle/lib/route.svelte'
  import { AIDE_ATELIER, ESPACE_IA, nomLisible } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { HARNAIS, LOCAL, MODELES_CLAUDE, cleModele, groupesModeles, nomProjet, problemeRoles, resumeOutil, texteDuree, vitesse, type Harnais } from './atelier'
  import { atelier, type Vive } from './atelier.svelte'
  import { colonne } from './interface.svelte'
  import IaChamp from './IaChamp.svelte'
  import IaChoixModele from './IaChoixModele.svelte'
  import IaErreur from './IaErreur.svelte'
  import IaAtelierModeles from './IaAtelierModeles.svelte'
  import IaAtelierReglages from './IaAtelierReglages.svelte'
  import IaAtelierSuivi from './IaAtelierSuivi.svelte'

  let { id }: { id?: string } = $props()

  let vive = $state<Vive | null>(null)
  let charge = $state(false)
  let panne = $state('')
  let erreur = $state('')
  let panneSession = $state('')
  let fil = $state<HTMLElement>()
  let reglages = $state(false)
  let suivi = $state(colonne.large)
  let collant = $state(true)
  let dossier = $state('')
  let harnais = $state<Harnais>('pi')
  let modele = $state('')
  let toutAutoriser = $state(false)
  let renfort = $state(true)
  let choixModeles = $state(false)
  let maintenant = $state(Date.now())
  let boutonProjet = $state<HTMLButtonElement>()

  const cle = $derived(id ? `a-${id}` : 'atelier')
  const harnaisActif = $derived(vive?.session.harnais ?? harnais)
  const modeleActif = $derived(vive ? vive.session.modele : modele)
  const groupesPi = $derived(groupesModeles(atelier.locaux, [...atelier.modelesPi, ...(vive?.modeles ?? [])].filter((m, i, t) => t.findIndex((x) => cleModele(x) === cleModele(m)) === i)))
  const optionsModele = $derived(harnaisActif === 'claude' ? MODELES_CLAUDE : atelier.locaux)
  const libelleModele = $derived((harnaisActif === 'claude' ? MODELES_CLAUDE : groupesPi.flatMap((g) => g.options)).find((o) => o.valeur === modeleActif)?.label ?? (modeleActif ? nomLisible(`${modeleActif.slice(modeleActif.indexOf('/') + 1)}.gguf`) : 'Modèle par défaut'))
  const enLigne = $derived(harnaisActif === 'pi' && !!modeleActif && !modeleActif.startsWith(`${LOCAL}/`))
  const probleme = $derived(problemeRoles(atelier.index.roles, atelier.locaux.map((l) => l.valeur)))
  const pret = $derived(harnais === 'pi' ? !!atelier.etat?.pi : harnais === 'claude' ? !!atelier.etat?.claude : !!atelier.etat?.claude && !!atelier.etat.pi && !probleme)
  const manque = $derived(!vive && atelier.etat ? (harnais !== 'claude' && !atelier.etat.pi ? 'L’Atelier a besoin de Pi, un petit programme gratuit qui écrit le code.' : harnais !== 'pi' && !atelier.etat.claude ? 'Claude Code est introuvable sur cet ordinateur : installe-le, puis connecte-toi une fois.' : harnais === 'orchestre' && probleme ? `${probleme} Les rôles se choisissent dans les réglages de l’Atelier.` : '') : '')

  const modelePar = (h: Harnais) => (h === 'pi' ? atelier.index.modelePi || atelier.localActif : h === 'claude' ? atelier.index.modeleClaude : '')

  async function charger() {
    try {
      await atelier.charger()
      dossier ||= atelier.index.projets[0] ?? ''
      modele = modelePar(harnais)
      charge = true
      panne = ''
    } catch (e) {
      panne = texteErreur(e)
    }
  }
  void charger()

  async function lireSession() {
    const cible = id
    if (!cible) return
    try {
      const v = await atelier.lire(cible)
      if (id !== cible) return
      vive = v
      panneSession = ''
      void enBas()
    } catch (e) {
      if (id === cible) panneSession = texteErreur(e)
    }
  }

  $effect(() => {
    void id
    erreur = ''
    panneSession = ''
    vive = null
    collant = true
    if (id) void lireSession()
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
    const cible = vive?.session.harnais === 'orchestre' && suivi ? vive.session.id : null
    const occupe = !!vive?.occupe
    if (!cible) return
    const lire = () => void atelier.suivreOrchestre(cible).catch(() => {})
    lire()
    if (!occupe) return
    const minuterie = setInterval(lire, 2000)
    return () => {
      clearInterval(minuterie)
      lire()
    }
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
    modele = modelePar(h)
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

  function modelesEnLigne() {
    choixModeles = true
    if (!atelier.modelesPi.length) void atelier.sonder()
  }

  function choisirModele(valeur: string) {
    if (!vive || !id) {
      modele = valeur
      return
    }
    void atelier.choisirModele(id, valeur).catch((e) => (erreur = texteErreur(e)))
  }

  async function envoyer() {
    const texte = ia.saisie(cle).texte.trim()
    if (!texte) return
    erreur = ''
    if (id && vive) {
      ia.ecrire(cle, { texte: '' })
      collant = true
      void atelier.envoyer(id, texte)
      return
    }
    if (!dossier || !pret) return
    try {
      const nouvel = await atelier.creer({ dossier, harnais, modele, toutAutoriser, renfort, texte })
      ia.ecrire('atelier', { texte: '' })
      router.go(hrefs.space(ESPACE_IA, `a-${nouvel}`))
    } catch (e) {
      erreur = texteErreur(e)
    }
  }

  completerEntete(() => (vive ? { titre: vive.session.titre, detail: `${nomProjet(vive.session.dossier)} · ${HARNAIS.find((h) => h.valeur === vive?.session.harnais)?.libelle}`, outils } : { outils }))
</script>

{#snippet outils()}
  {#if vive && vive.session.harnais !== 'pi'}<BoutonIcone icone="courbe" label="Suivi de la session" actif={suivi && !reglages} onclick={() => { suivi = reglages || !suivi; reglages = false }} />{/if}
  <BoutonIcone icone="reglages" label="Réglages de l’Atelier" actif={reglages} onclick={() => (reglages = !reglages)} />
{/snippet}

<div class="ia-atelier">
  <section class="ia-centre at-centre">
    {#if !charge}
      <Attente titre="L’Atelier ne s’ouvre pas" erreur={panne} reessayer={charger} texte="Ouverture de l’Atelier…" />
    {:else if atelier.etat && !atelier.etat.disponible}
      <EtatVide icone="commande" titre="Atelier indisponible" texte="L’Atelier lance Pi ou Claude Code sur cet ordinateur : il n’existe que dans l’application Windows." />
    {:else}
      <div class="at-fil" class:vide={!id} bind:this={fil} onscroll={defilement}>
        {#if id && !vive}
          <Attente titre="Cette session ne s’ouvre pas" erreur={panneSession} reessayer={lireSession} texte="Lecture de la session…" />
        {:else if vive}
          <div class="at-colonne">
            {#each vive.session.tours as t, i (i)}
              {#if t.role === 'user'}
                <p class="at-demande">{t.blocs.map((b) => (b.genre === 'outil' ? '' : b.texte)).join('')}</p>
              {:else}
                <div class="at-reponse">
                  {#each t.blocs as b, j (j)}
                    {#if b.genre === 'texte'}
                      {#if b.texte}<div class="at-texte ia-md">{@html renderDocument(b.texte)}</div>{/if}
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
                    <span class="at-mesures" title={[v && `${v.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} jetons/s`, t.mesures.sortie && `${t.mesures.sortie.toLocaleString('fr-FR')} jetons`].filter(Boolean).join(' · ') || undefined}>{texteDuree(t.mesures.duree)}</span>
                  {/if}
                  {#if t.erreur}<IaErreur brut={t.erreur} />{/if}
                </div>
              {/if}
            {/each}
          </div>
        {:else}
          <div class="at-accueil">
            <h2 class="ia-question">Qu’est-ce qu’on fait ?</h2>
            <p class="v-note">{AIDE_ATELIER}</p>
            {#if manque}<Alerte ton="info">{manque}{#snippet action()}{#if !atelier.etat?.pi}<Bouton variante="lien" compact onclick={() => (reglages = true)}>Installer Pi</Bouton>{:else if harnais === 'orchestre' && probleme}<Bouton variante="lien" compact onclick={() => (reglages = true)}>Choisir les rôles</Bouton>{/if}{/snippet}</Alerte>{/if}
          </div>
        {/if}
      </div>

      {#if !collant && vive}<button class="at-bas" onclick={() => { collant = true; void enBas() }}><Icon name="bas" size={14} /> Aller en bas</button>{/if}

      {#if vive || !id}
        <div class="at-saisie">
        <IaChamp {cle} mode="atelier" placeholder={vive ? 'Écris la suite' : 'Dis ce qu’il faut faire dans le dossier…'} lignes={vive ? 1 : 3} joindre={false} suivi occupe={!!vive?.occupe} envoi={vive?.occupe ? 'Envoyer pendant la réponse' : 'Envoyer'} desactive={!vive && (!dossier || !pret)} onenvoyer={envoyer} onarreter={() => id && atelier.arreter(id).catch((e) => (erreur = texteErreur(e)))}>
          {#snippet avant()}<IaErreur brut={erreur} />{/snippet}
          {#snippet outils()}
            {#if !vive}<Bouton variante="contour" compact icone="dossier" bind:element={boutonProjet} onclick={menuProjet} title={dossier || undefined}><span class="at-libelle">{dossier ? nomProjet(dossier) : 'Choisir un dossier'}</span><Icon name="chevron" size={14} /></Bouton>{/if}
            {#if harnaisActif !== 'orchestre'}<IaChoixModele options={optionsModele} actif={modeleActif} libelle={libelleModele} genre={harnaisActif === 'pi' ? 'texte' : undefined} desactive={vive?.occupe} suite={harnaisActif === 'pi' ? [{ label: 'Modèles en ligne…', run: modelesEnLigne }] : []} onchoisir={choisirModele} />{/if}
          {/snippet}
        </IaChamp>
        {#if !vive}
          <div class="at-options">
            <Segments label="Programme" valeur={harnais} onchange={changerHarnais} options={HARNAIS.map((h) => ({ valeur: h.valeur, label: h.libelle }))} />
            {#if harnais !== 'pi'}<Interrupteur bind:checked={toutAutoriser} classeTexte="v-note">Tout autoriser</Interrupteur>{/if}
            {#if harnais !== 'claude'}<Interrupteur bind:checked={renfort} classeTexte="v-note" title="Corrige les erreurs courantes des petits modèles">Aider les petits modèles</Interrupteur>{/if}
          </div>
          <p class="v-note">
            {#if harnais === 'pi'}Pi lance les commandes et modifie les fichiers du dossier sans demander.{enLigne ? ' Cette IA est en ligne : elle envoie des fichiers du dossier à son fournisseur.' : ''}
            {:else}{harnais === 'orchestre' ? 'Claude prépare un plan et te le montre, puis les IA de cet ordinateur écrivent le code, dans une copie à part que tu publies toi-même. ' : ''}Claude Code envoie des fichiers du dossier à Anthropic. {toutAutoriser ? 'Il lance les commandes et modifie les fichiers sans demander.' : 'Sans « Tout autoriser », il renonce à ce qui demande ton accord.'}{/if}
          </p>
        {/if}
        </div>
      {/if}
    {/if}
  </section>
  {#if reglages}<IaAtelierReglages onfermer={() => (reglages = false)} />
  {:else if suivi && vive && vive.session.harnais !== 'pi'}<IaAtelierSuivi session={vive.session} etat={atelier.orchestres[vive.session.id] ?? null} {maintenant} onfermer={() => (suivi = false)} />{/if}
</div>

{#if choixModeles}<IaAtelierModeles groupes={groupesPi} valeur={modeleActif} sondage={atelier.sondage.en} onchoisir={choisirModele} onactualiser={() => atelier.sonder()} onclose={() => (choixModeles = false)} />{/if}

<style>
  .at-centre { position: relative; min-height: 0; }
  .at-fil { flex: 1; min-height: 0; overflow-y: auto; padding: var(--espace-6) var(--espace-4) var(--espace-4); }
  .at-fil.vide { flex: none; max-height: 60%; padding: clamp(var(--espace-4), 8vh, 72px) var(--espace-4) var(--espace-4); }
  .at-colonne { max-width: 760px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--espace-4); }
  .at-accueil { max-width: 760px; width: 100%; margin: 0 auto; display: flex; flex-direction: column; gap: 8px; }
  .at-accueil p { margin: 0; }
  .at-demande { align-self: flex-end; margin: 0; max-width: 85%; padding: 10px 14px; border-radius: var(--r-l); background: var(--papier-3); white-space: pre-wrap; overflow-wrap: anywhere; }
  .at-reponse { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .at-texte { overflow-wrap: anywhere; line-height: 1.55; }
  .at-texte :global(> :first-child) { margin-top: 0; }
  .at-texte :global(> :last-child) { margin-bottom: 0; }
  .at-texte :global(pre) { overflow-x: auto; padding: 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .at-reflexion { color: var(--gris); font-size: 14px; }
  .at-reflexion summary, .at-outil summary { cursor: pointer; list-style: none; }
  .at-reflexion summary { display: flex; align-items: center; min-height: var(--cible); }
  .at-reflexion summary::-webkit-details-marker, .at-outil summary::-webkit-details-marker { display: none; }
  .at-reflexion p { white-space: pre-wrap; margin: 6px 0 0; padding-left: 12px; border-left: 2px solid var(--trait-fort); }
  .at-outil { font-size: 12.5px; border-radius: var(--r-s); }
  .at-outil[open] { background: var(--surface); border: 1px solid var(--trait); }
  .at-outil summary { display: flex; align-items: center; gap: 8px; padding: 3px 8px; min-width: 0; min-height: var(--cible); border-radius: var(--r-s); color: var(--encre-2); }
  .at-outil summary:hover { background: var(--papier-2); }
  .at-arg { color: var(--gris); font-family: var(--mono, ui-monospace, monospace); min-width: 0; }
  .at-puce { flex: none; width: 6px; height: 6px; border-radius: 999px; background: var(--trait-fort); }
  .at-puce.actif { background: var(--rose-fonce); animation: at-pulse 1s ease-in-out infinite; }
  .at-puce.ko { background: var(--danger, #c0392b); }
  .at-outil pre { margin: 0; padding: 8px 10px; border-top: 1px solid var(--trait); max-height: 320px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; }
  .at-sortie { background: var(--papier-2); }
  .at-travail { display: inline-flex; align-items: center; gap: 8px; padding: 4px 2px; font-size: 14px; color: var(--gris); }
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
  .at-saisie { width: 100%; max-width: calc(760px + 2 * var(--espace-4)); margin: 0 auto; box-sizing: border-box; }
  .at-saisie :global(form.ia-saisie) { max-width: none; }
  .at-saisie > p, .at-options { margin: 0; padding: 0 var(--espace-4) var(--espace-3); }
  .at-options { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; }
  .at-libelle { display: inline-block; max-width: 160px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; }
</style>
