<script lang="ts">
  import type { Snippet } from 'svelte'
  import { Alerte, Annonce, Attente, Bouton, BoutonIcone, ChampDate, ChampRecherche, ChoixPersonne, ConfirmModal, ContextMenu, confirmer, Courbes, ctx, EntetePage, EtatVide, Etiquette, garder, Icon, Interrupteur, Loader, LogoChargement, menuFrom, MiniCourbe, Modal, NOMS_ICONES, Progression, Puce, pieger, saisir, Segments, Squelette, BarreActions, BoutonFichier, PanneauReglages } from '../src/index'
  import type { MenuItem } from '../src/index'
  import { FAMILLES, FICHES } from '../doc/fiches'

  const HEURES = Array.from({ length: 24 }, (_, i) => new Date(2026, 0, 1, i).getTime())
  const THEMES = [{ valeur: 'light', label: 'Papier' }, { valeur: 'sepia', label: 'Sépia' }, { valeur: 'dark', label: 'Fusain' }, { valeur: 'nuit', label: 'Nuit' }, { valeur: 'oled', label: 'OLED' }]

  let { autonome = false }: { autonome?: boolean } = $props()

  const depart = typeof document === 'undefined' ? 'light' : (document.documentElement.dataset.theme ?? 'light')
  let pageDemo = $state('compte')
  let theme = $state(depart)
  $effect(() => { document.documentElement.dataset.theme = theme })
  $effect(() => () => { if (!autonome) document.documentElement.dataset.theme = depart })
  const aller = (e: MouseEvent, nom: string) => { e.preventDefault(); document.getElementById(`vitrine-${nom}`)?.scrollIntoView({ block: 'start' }) }

  let occupe = $state(false)
  let bascule = $state(false)
  let fichiers = $state('')
  let interrupteur = $state(true)
  let recherche = $state('')
  let choisies = $state<string[]>([])
  const GENS = [
    { cle: 'theo', nom: 'Théo Martin', pseudo: 'theo', detail: 'Message privé', groupe: 'Personnes' },
    { cle: 'odile', nom: 'Tante Odile', pseudo: 'odile_b', detail: 'Famille', groupe: 'Personnes' },
    { cle: 'ines', nom: 'Inès', pseudo: 'ines', detail: 'Famille', groupe: 'Personnes' },
    { cle: 'general', nom: '# général', detail: 'Famille', groupe: 'Salons' },
  ]
  let lancee = $state('')
  let date = $state('2026-12-07')
  let heure = $state('2026-12-07T18:30')
  let periode = $state('semaine')
  let onglet = $state('films')
  let puces = $state(['texte'])
  let personnes = $state(['Alice', 'Bastien', 'Chloé'])
  let progression = $state(42)
  let modale = $state(false)
  let boite = $state(false)
  let menuBouton = $state<HTMLButtonElement>()
  let retour = $state('')
  let filtreIcones = $state('')

  const icones = $derived(NOMS_ICONES.filter((n) => n.includes(filtreIcones.trim().toLowerCase())))
  const travailler = () => { occupe = true; setTimeout(() => (occupe = false), 1500) }
  let volumeDemo = $state(100)
  const entrees = (): MenuItem[] => [{ label: 'Réactions', rapides: ['👍', '❤️', '😂'].map((texte) => ({ label: `Réagir avec ${texte}`, texte, run: () => (retour = texte) })) }, { label: 'Copier', icone: 'copie', run: () => (retour = 'Copier') }, { label: 'Imprimer', icone: 'note', aide: 'Se fait depuis un ordinateur', inactif: true, run: () => {} }, { label: 'Renommer', run: () => (retour = 'Renommer') }, { label: 'Volume', curseur: { valeur: volumeDemo, min: 0, max: 200, pas: 5, unite: ' %', onchange: (v) => (volumeDemo = v) } }, { label: 'Notifications', suite: () => ['Tous les messages', 'Rien'].map((label) => ({ label, checked: retour === label, run: () => (retour = label) })) }, { label: 'Supprimer', danger: true, sep: true, run: () => (retour = 'Supprimer') }]
</script>

{#snippet demoBouton()}
  <div class="ligne">
    <Bouton onclick={travailler} {occupe}>Plein</Bouton>
    <Bouton variante="contour">Contour</Bouton>
    <Bouton variante="discret">Discret</Bouton>
    <Bouton variante="rose" icone="plus">Rose</Bouton>
    <Bouton variante="lien">Lien</Bouton>
  </div>
  <div class="ligne">
    <Bouton compact danger>Supprimer</Bouton>
    <Bouton compact variante="contour" danger>Retirer</Bouton>
    <Bouton compact disabled>Désactivé</Bouton>
  </div>
{/snippet}

{#snippet demoBoutonIcone()}
  <div class="ligne">
    <BoutonIcone icone="x" label="Fermer" raccourci="Échap" />
    <BoutonIcone icone="gens" label="Membres" actif={bascule} onclick={() => (bascule = !bascule)} />
    <BoutonIcone icone="sliders" label="Réglages" taille="sm" />
    <BoutonIcone icone="mic-off" label="Micro" taille="lg" />
    <BoutonIcone icone="edit" label="Modifier" disabled />
  </div>
{/snippet}

{#snippet demoBoutonFichier()}
  <div class="ligne">
    <BoutonFichier compact accept="image/*" onfichiers={(f) => (fichiers = f.map((x) => x.name).join(', '))}>Choisir une image</BoutonFichier>
    <BoutonFichier label="Joindre des fichiers" multiple onfichiers={(f) => (fichiers = f.map((x) => x.name).join(', '))} />
    <span class="v-note">{fichiers || 'Aucun fichier choisi'}</span>
  </div>
{/snippet}

{#snippet demoBarreActions()}
  <BarreActions active={interrupteur} message={interrupteur ? 'Modifications non enregistrées' : 'Aucune modification'}>
    <Bouton variante="contour" disabled={!interrupteur} onclick={() => (interrupteur = false)}>Annuler</Bouton>
    <Bouton disabled={!interrupteur} onclick={() => (interrupteur = false)}>Enregistrer</Bouton>
  </BarreActions>
{/snippet}

{#snippet demoInterrupteur()}
  <Interrupteur bind:checked={interrupteur}>Aperçu des liens ({interrupteur ? 'activé' : 'désactivé'})</Interrupteur>
  <Interrupteur disabled>Option indisponible</Interrupteur>
{/snippet}

{#snippet demoChampRecherche()}
  <ChampRecherche label="Rechercher un film" bind:valeur={recherche} delai={300} onrecherche={(v) => (lancee = v)} />
  <ChampRecherche label="Rechercher dans les notes" arrondi />
  <p class="v-note">Recherche lancée : « {lancee} »</p>
{/snippet}

{#snippet photoGens(p: { nom: string })}<span class="plbls-avatar plbls-avatar--sm" aria-hidden="true">{p.nom.replace('# ', '').charAt(0)}</span>{/snippet}

{#snippet demoChoixPersonne()}
  <ChoixPersonne label="Envoyer à" gens={GENS} photo={photoGens} />
  <ChoixPersonne label="Membres ayant accès" gens={GENS.slice(0, 3)} multiple bind:choix={choisies} photo={photoGens} />
{/snippet}

{#snippet demoChampDate()}
  <div class="ligne">
    <ChampDate label="Jour" bind:value={date} />
    <ChampDate type="datetime-local" label="Début" bind:value={heure} />
  </div>
{/snippet}

{#snippet demoEntetePage()}
  <div class="page">
    <EntetePage titre="Albums" detail="4 albums" onmenu={() => (retour = 'Menu')} recherche={{ label: 'Rechercher dans tes photos', placeholder: 'Rechercher', valeur: recherche, oninput: (v) => (recherche = v) }}>
      {#snippet action()}<Bouton icone="plus" onclick={() => (retour = 'Nouvel album')}>Nouvel album</Bouton>{/snippet}
    </EntetePage>
  </div>
{/snippet}

{#snippet demoPanneauReglages()}
  <div class="reglages">
    <PanneauReglages titre="Paramètres" role="region" pages={[{ id: 'compte', label: 'Compte', icone: 'perso' }, { id: 'sons', label: 'Sons', icone: 'vol' }]} courante={pageDemo} enPage titrePage={pageDemo === 'sons' ? 'Sons' : 'Compte'} onchoisir={(id) => (pageDemo = id)} onliste={() => (retour = 'liste')} onfermer={() => (retour = 'fermer')}>
      <p class="v-note">Le contenu de la page.</p>
    </PanneauReglages>
  </div>
{/snippet}

{#snippet demoSegments()}
  <Segments label="Période" bind:valeur={periode} options={[{ valeur: 'semaine', label: 'Semaine' }, { valeur: 'mois', label: 'Mois' }, { valeur: 'annee', label: 'Année' }]} />
  <Segments label="Rubriques" mode="onglets" apparence="onglets" bind:valeur={onglet} options={[{ valeur: 'films', label: 'Films', compte: 12 }, { valeur: 'series', label: 'Séries', compte: 4 }, { valeur: 'docs', label: 'Documentaires', desactive: true }]} />
  <Segments label="Type de salon" mode="radios" apparence="puces" bind:valeur={puces[0]} options={[{ valeur: 'texte', label: 'Texte', icone: 'hash' }, { valeur: 'vocal', label: 'Vocal', icone: 'volume' }, { valeur: 'cinema', label: 'Cinéma', icone: 'film' }]} />
{/snippet}

{#snippet demoAnnonce()}
  <Annonce icone="etincelle" onclick={() => {}} onecarter={() => {}}>Nouveautés : <strong>La recherche va plus vite</strong></Annonce>
  <Annonce icone="telecharge">Version <strong>2.4.0</strong>{#snippet action()}<Bouton compact>Mettre à jour</Bouton>{/snippet}</Annonce>
{/snippet}

{#snippet demoAlerte()}
  <Alerte>Les nouveautés sont publiées chaque semaine.</Alerte>
  <Alerte ton="ok" titre="Enregistré">Vos réglages sont à jour.</Alerte>
  <Alerte ton="attention">Votre stockage est presque plein.</Alerte>
  <Alerte ton="danger">Impossible de charger l’historique.
    {#snippet action()}<Bouton variante="lien" compact>Réessayer</Bouton>{/snippet}
  </Alerte>
{/snippet}

{#snippet demoAttente()}
  <Attente texte="Chargement des notes…" reessayer={() => {}} />
  <Attente erreur="Impossible de lire tes notes." reessayer={() => {}} />
  <Attente titre="Tirelire ne répond pas" erreur reessayer={() => {}} />
{/snippet}

{#snippet demoEtatVide()}
  <EtatVide icone="film" titre="Rien à voir" texte="Aucun film pour ces filtres.">
    {#snippet action()}<Bouton compact variante="contour">Effacer les filtres</Bouton>{/snippet}
  </EtatVide>
  <EtatVide discret>Aucune conversation. Utilise le bouton « + » pour écrire à quelqu’un.</EtatVide>
{/snippet}

{#snippet demoSquelette()}
  <div class="ligne" style="align-items: flex-start; width: 100%"><Squelette forme="rond" /><span style="flex: 1"><Squelette nombre={3} label="Chargement" /></span><Squelette forme="bloc" largeur="96px" hauteur="140px" /></div>
{/snippet}

{#snippet demoLoader()}
  <div class="ligne"><Loader size="sm" /><Loader /><Loader text="Chargement des titres" /></div>
{/snippet}

{#snippet demoProgression()}
  <Progression label="Téléchargement" valeur={progression} />
  <Progression label="Stockage utilisé" valeur={progression} seuilDanger={0.9} ton="rose" />
  <input type="range" min="0" max="100" bind:value={progression} aria-label="Valeur de démonstration" />
{/snippet}

{#snippet demoCourbes()}
  <Courbes label="Températures de démonstration" instants={HEURES} series={[{ nom: 'Salon', valeurs: HEURES.map((_, i) => (i === 12 ? null : 20 + Math.sin(i / 4) * 3)) }, { nom: 'Cave', valeurs: HEURES.map((_, i) => 14 + Math.cos(i / 5)) }]} debut={HEURES[0]} fin={HEURES[23]} ecart={3_600_000} formater={(v) => `${v.toLocaleString('fr-FR', { maximumFractionDigits: 1 })} °C`} dater={(t) => new Date(t).toLocaleTimeString('fr-FR', { timeStyle: 'short' })} />
{/snippet}

{#snippet demoMiniCourbe()}
  <MiniCourbe instants={HEURES} valeurs={HEURES.map((_, i) => 40 + Math.sin(i / 4) * 6)} debut={HEURES[0]} fin={HEURES[23]} ecart={3_600_000} seuil={45} />
{/snippet}

{#snippet demoEtiquette()}
  <div class="ligne">
    <Etiquette>Neutre</Etiquette><Etiquette ton="ok">Disponible</Etiquette><Etiquette ton="attention">En attente</Etiquette>
    <Etiquette ton="danger" icone="alerte">Erreur</Etiquette><Etiquette ton="info">Info</Etiquette><Etiquette ton="rose">Nouveau</Etiquette><Etiquette ton="encre">Admin</Etiquette>
  </div>
{/snippet}

{#snippet demoPuce()}
  <div class="ligne">
    {#each personnes as p (p)}<Puce onretirer={() => (personnes = personnes.filter((x) => x !== p))} labelRetirer="Retirer {p}">{p}</Puce>{/each}
    <Puce icone="film" actif={bascule} onclick={() => (bascule = !bascule)}>À bascule</Puce>
    <Puce contour>Contour</Puce>
  </div>
{/snippet}

{#snippet demoIcon()}
  <ChampRecherche label="Filtrer les icônes" bind:valeur={filtreIcones} />
  <ul class="icones">
    {#each icones as n (n)}<li title={n}><Icon name={n} size={20} /><span class="v-mono v-mute">{n}</span></li>{/each}
  </ul>
{/snippet}

{#snippet demoLogoChargement()}
  <div class="logo"><LogoChargement /></div>
{/snippet}

{#snippet demoModal()}
  <Bouton onclick={() => (modale = true)}>Ouvrir la modale</Bouton>
  {#if modale}
    <Modal title="Importer des titres" onclose={() => (modale = false)}>
      <p>Le corps de la modale.</p>
      {#snippet pied()}
        <Bouton variante="contour" onclick={() => (modale = false)}>Annuler</Bouton>
        <Bouton onclick={() => (modale = false)}>Importer</Bouton>
      {/snippet}
    </Modal>
  {/if}
{/snippet}

{#snippet demoConfirmModal()}
  <div class="ligne">
    <Bouton danger onclick={async () => (retour = (await confirmer({ titre: 'Supprimer ce message ?', message: 'Cette action est définitive.', action: 'Supprimer', destructif: true })) ? 'Supprimé' : 'Annulé')}>Confirmer</Bouton>
    <Bouton variante="contour" onclick={async () => (retour = (await saisir({ titre: 'Renommer le salon', saisie: { label: 'Nom', valeur: 'général' } })) ?? 'Annulé')}>Saisir</Bouton>
    <Bouton variante="contour" onclick={async () => (retour = (await garder('Le rôle « Organisation » a été modifié.', async () => true)) ? 'Parti' : 'Resté')}>Garder</Bouton>
  </div>
  <p class="v-note">Réponse : {retour}</p>
{/snippet}

{#snippet demoContextMenu()}
  <div class="zone" use:ctx={entrees}>Clic droit ici</div>
  <Bouton variante="contour" icone="bas" bind:element={menuBouton} onclick={() => menuFrom(menuBouton!, entrees())}>Menu ancré</Bouton>
  <p class="v-note">Choix : {retour} · Volume : {volumeDemo} %</p>
{/snippet}

{#snippet confirmerSaisir()}{@render demoConfirmModal()}{/snippet}
{#snippet ctxMenuFrom()}{@render demoContextMenu()}{/snippet}
{#snippet focus()}
  <Bouton variante="contour" onclick={() => (boite = !boite)}>{boite ? 'Fermer' : 'Ouvrir'} une boîte piégée</Bouton>
  {#if boite}
    <div class="v-card piege" role="dialog" aria-modal="true" aria-label="Boîte piégée" use:pieger>
      <p>La tabulation reste dans cette boîte.</p>
      <div class="ligne"><Bouton compact>Un</Bouton><Bouton compact>Deux</Bouton><Bouton compact variante="contour" onclick={() => (boite = false)}>Fermer</Bouton></div>
    </div>
  {/if}
{/snippet}

{#if autonome}
  <ConfirmModal />
  <ContextMenu />
{/if}

<div class="vitrine" class:autonome>
  <nav class="sommaire" aria-label="Composants">
    <p class="v-eyebrow">@plbls/ui-svelte</p>
    {#each FAMILLES as famille (famille)}
      <p class="famille">{famille}</p>
      {#each FICHES.filter((f) => f.famille === famille) as f (f.nom)}<a href="#vitrine-{f.nom}" onclick={(e) => aller(e, f.nom)}>{f.nom}</a>{/each}
    {/each}
  </nav>
  <main>
    <header class="tete">
      {#if autonome}<h1 class="v-titre">Composants</h1>{:else}<p class="v-note">Catalogue de @plbls/ui-svelte : chaque composant, ses props, un exemple et ses règles d’accessibilité, puis les classes CSS.</p>{/if}
      <Segments label="Thème" bind:valeur={theme} options={THEMES} />
    </header>
    {#each FICHES as f (f.nom)}
      {@const demos: Record<string, Snippet> = { Bouton: demoBouton, BoutonIcone: demoBoutonIcone, BoutonFichier: demoBoutonFichier, ChoixPersonne: demoChoixPersonne, EntetePage: demoEntetePage, BarreActions: demoBarreActions, Interrupteur: demoInterrupteur, ChampRecherche: demoChampRecherche, ChampDate: demoChampDate, Segments: demoSegments, PanneauReglages: demoPanneauReglages, Annonce: demoAnnonce, Alerte: demoAlerte, Attente: demoAttente, EtatVide: demoEtatVide, Loader: demoLoader, Squelette: demoSquelette, Progression: demoProgression, Courbes: demoCourbes, MiniCourbe: demoMiniCourbe, Etiquette: demoEtiquette, Puce: demoPuce, Icon: demoIcon, LogoChargement: demoLogoChargement, Modal: demoModal, ConfirmModal: demoConfirmModal, ContextMenu: demoContextMenu, 'confirmer · garder · saisir': confirmerSaisir, 'ctx · menuFrom': ctxMenuFrom, 'pieger · bouclerTab · surcoucheOuverte': focus }}
      <section class="v-card fiche" id="vitrine-{f.nom}">
        <h2>{f.nom}</h2>
        <p>{f.resume.replaceAll('`', '')}</p>
        {#if f.remplace}<p class="v-note"><b>Remplace</b> : {f.remplace}</p>{/if}
        {#if f.preferer}<p class="v-note"><b>À préférer</b> : {f.preferer}</p>{/if}
        {#if f.html}<div class="demo ligne">{@html f.exemple}</div>{:else if demos[f.nom]}<div class="demo">{@render demos[f.nom]()}</div>{/if}
        {#if f.props.length}
          <table>
            <thead><tr><th>Prop</th><th>Type</th><th>Défaut</th><th>Rôle</th></tr></thead>
            <tbody>{#each f.props as p (p.nom)}<tr><td class="v-mono">{p.nom}</td><td class="v-mono">{p.type.replaceAll('\\|', '|').replaceAll('`', '')}</td><td class="v-mono">{p.defaut ?? ''}</td><td>{p.role}</td></tr>{/each}</tbody>
          </table>
        {/if}
        <pre><code>{f.exemple}</code></pre>
        {#if f.accessibilite}<p class="v-note"><b>Accessibilité</b> : {f.accessibilite}</p>{/if}
      </section>
    {/each}
  </main>
</div>

<style>
  .page { display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--trait); border-radius: var(--r); }
  .vitrine { display: grid; grid-template-columns: 220px minmax(0, 1fr); align-items: start; }
  .vitrine.autonome { grid-template-columns: 240px minmax(0, 1fr); min-height: 100dvh; }
  .sommaire { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; max-height: 100dvh; padding: 24px 16px; overflow-y: auto; border-right: 1px solid var(--trait); }
  .autonome .sommaire { height: 100dvh; }
  .vitrine:not(.autonome) .sommaire { max-height: calc(100dvh - 120px); padding: 0 16px 0 0; }
  .sommaire > * { flex: none; max-width: 100%; overflow-wrap: anywhere; }
  .sommaire a { min-height: var(--cible); padding: 4px 8px; align-content: center; border-radius: var(--r-xs); color: var(--encre-2); font-size: 14px; text-decoration: none; }
  .sommaire a:hover { background: var(--papier-2); color: var(--encre); }
  .famille { margin: 14px 0 4px; color: var(--gris); font-size: 12px; font-weight: 700; }
  main { display: grid; grid-template-columns: minmax(0, 1fr); gap: 20px; max-width: 980px; min-width: 0; padding: 24px 32px 64px; }
  .tete :global(.v-seg) { max-width: 100%; flex-wrap: wrap; border-radius: var(--r-l); }
  .vitrine:not(.autonome) main { padding: 0 0 32px 24px; }
  .tete { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; }
  .fiche { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; min-width: 0; scroll-margin-top: 16px; }
  .fiche h2 { margin: 0; font-family: var(--f-titre); }
  .fiche p { margin: 0; }
  .demo { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; padding: 20px; border-radius: var(--r); background: var(--papier); }
  .ligne { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  table { width: 100%; border-collapse: collapse; font-size: 14px; }
  th { padding: 6px 8px; border-bottom: 1px solid var(--trait); color: var(--gris); font-family: var(--f-mono); font-size: var(--t-min); font-weight: 400; text-align: left; text-transform: uppercase; }
  td { padding: 6px 8px; border-bottom: 1px solid var(--trait); vertical-align: top; }
  pre { margin: 0; padding: 14px; overflow-x: auto; border-radius: var(--r); background: var(--papier-2); font-family: var(--f-mono); font-size: 12px; }
  .icones { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: 6px; margin: 0; padding: 0; list-style: none; }
  .icones li { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 6px; overflow: hidden; }
  .logo { width: 64px; height: 64px; }
  .zone { display: grid; place-items: center; height: 80px; border: 1.5px dashed var(--trait-fort); border-radius: var(--r); color: var(--gris); }
  .piege { display: grid; gap: 10px; }
  @container (max-width: 760px) {
    .vitrine, .vitrine.autonome { grid-template-columns: minmax(0, 1fr); }
    thead { display: none; }
    table, tbody, tr, td { display: block; }
    tr { padding: 6px 0; border-bottom: 1px solid var(--trait); }
    td { padding: 0; border: 0; overflow-wrap: anywhere; }
    pre { white-space: pre-wrap; overflow-wrap: anywhere; }
    .fiche { overflow-wrap: anywhere; }
    .demo :global(:is(.v-seg, .v-tabs)) { flex-wrap: wrap; }
    .sommaire, .autonome .sommaire { position: static; flex-flow: row wrap; height: auto; max-height: none; border-right: 0; border-bottom: 1px solid var(--trait); }
    .famille { flex-basis: 100%; }
    .vitrine:not(.autonome) main { padding: 16px 0 32px; }
  }
  .reglages { display: flex; height: 320px; overflow: hidden; }
</style>
