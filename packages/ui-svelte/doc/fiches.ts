import { CLASSES } from './classes'

export type Prop = { nom: string; type: string; defaut?: string; role: string }

export type Fiche = {
  nom: string
  famille: 'Actions' | 'Saisie' | 'Retour' | 'Navigation' | 'Surcouches' | 'Affichage' | 'Utilitaires' | 'Classes plbls-*' | 'Classes v-*'
  resume: string
  remplace?: string
  props: Prop[]
  exemple: string
  html?: boolean
  preferer?: string
  accessibilite?: string
}

export const FAMILLES: Fiche['famille'][] = ['Actions', 'Saisie', 'Navigation', 'Retour', 'Affichage', 'Surcouches', 'Utilitaires', 'Classes plbls-*', 'Classes v-*']

const COMPOSANTS: Fiche[] = [
  {
    nom: 'Bouton',
    famille: 'Actions',
    resume: 'Bouton texte du kit (`plbls-button`), avec ses variantes, son état occupé et une icône facultative.',
    remplace: '`<button class="plbls-button …">` écrit à la main, `.v-btn`, `.tir-bouton`, le couple `class:is-busy` + `disabled`.',
    props: [
      { nom: 'variante', type: `'plein' \\| 'contour' \\| 'discret' \\| 'lien' \\| 'rose'`, defaut: `'plein'`, role: 'Apparence.' },
      { nom: 'danger', type: 'boolean', defaut: 'false', role: 'Action destructrice (rouge).' },
      { nom: 'compact', type: 'boolean', defaut: 'false', role: 'Hauteur réduite (32 px).' },
      { nom: 'bloc', type: 'boolean', defaut: 'false', role: 'Prend toute la largeur.' },
      { nom: 'occupe', type: 'boolean', defaut: 'false', role: 'Travail en cours : désactivé, `aria-busy`, trait animé.' },
      { nom: 'icone', type: 'IconName', role: 'Icône avant le texte.' },
      { nom: 'element', type: 'HTMLButtonElement', role: 'Liable (`bind:element`) pour ancrer un menu.' },
      { nom: 'children', type: 'Snippet', role: 'Texte du bouton.' },
      { nom: '…', type: 'HTMLButtonAttributes', role: '`onclick`, `type` (défaut `button`), `disabled`, `title`, `class`…' },
    ],
    exemple: `<Bouton variante="contour" compact onclick={annuler}>Annuler</Bouton>
<Bouton danger occupe={envoi} onclick={supprimer}>Supprimer</Bouton>`,
  },
  {
    nom: 'BoutonIcone',
    famille: 'Actions',
    resume: 'Bouton carré qui ne montre qu’une icône (`v-ib`). Le nom accessible est obligatoire et sert aussi d’infobulle.',
    remplace: '`.ib`, `.v-ib`, `.tir-ib`, `.lightbox-ib`, `.ed-ib`, `.badge-btn`, `.grf-ib-mini`… et l’oubli de `aria-label`.',
    props: [
      { nom: 'icone', type: 'IconName', role: 'Icône affichée.' },
      { nom: 'label', type: 'string', role: 'Nom accessible (`aria-label`) et infobulle (`title`).' },
      { nom: 'raccourci', type: 'string', role: 'Ajouté à l’infobulle : « Fermer (Échap) ».' },
      { nom: 'titre', type: 'string', role: 'Infobulle plus courte que le libellé accessible (« Supprimer » pour « Supprimer la liste »). Par défaut : le libellé.' },
      { nom: 'taille', type: `'sm' \\| 'md' \\| 'lg'`, defaut: `'md'`, role: '30, 36 ou 48 px.' },
      { nom: 'tailleIcone', type: 'number', role: 'Taille de l’icône (15, 18 ou 20 px selon `taille`).' },
      { nom: 'actif', type: 'boolean', role: 'Bouton à bascule : pose `aria-pressed` (fond rose).' },
      { nom: 'nonLus', type: 'number', defaut: '0', role: 'Messages non lus : une pastille dans le coin, et « 3 messages non lus » ajouté au nom.' },
      { nom: 'element', type: 'HTMLButtonElement', role: 'Liable (`bind:element`).' },
      { nom: '…', type: 'HTMLButtonAttributes', role: '`onclick`, `type` (défaut `button`), `disabled`, `class`…' },
    ],
    exemple: `<BoutonIcone icone="x" label="Fermer" raccourci="Échap" onclick={onclose} />
<BoutonIcone icone="gens" label="Membres" actif={ouvert} onclick={basculer} />`,
    accessibilite: 'Sans `actif`, aucun `aria-pressed` n’est posé : un bouton d’action ne se lit pas comme une bascule.',
  },
  {
    nom: 'BoutonFichier',
    famille: 'Actions',
    resume: 'Vrai bouton (`Bouton`, ou `BoutonIcone` sans contenu) qui ouvre le choix de fichier : Tab s’y arrête, Entrée l’ouvre.',
    remplace: 'Les `label.plbls-button` et `label.v-ib` posés autour d’un `input type="file" hidden`, que le clavier saute.',
    props: [
      { nom: 'onfichiers', type: '(fichiers: File[]) => void', role: 'Appelé avec les fichiers choisis, jamais avec une liste vide. Le même fichier peut être choisi deux fois de suite.' },
      { nom: 'accept', type: 'string', role: 'Types proposés (`image/*`, `audio/*`…). À vérifier aussi dans `onfichiers`.' },
      { nom: 'multiple', type: 'boolean', defaut: 'false', role: 'Plusieurs fichiers à la fois.' },
      { nom: 'children', type: 'Snippet', role: 'Texte du bouton. Absent : le bouton n’est qu’une icône.' },
      { nom: 'label', type: 'string', defaut: `'Choisir un fichier'`, role: 'Nom du bouton quand il n’est qu’une icône.' },
      { nom: 'icone', type: 'IconName', role: 'Icône ; le trombone quand le bouton n’est qu’une icône.' },
      { nom: 'variante', type: 'comme Bouton', defaut: `'contour'`, role: 'Variante du bouton avec texte.' },
      { nom: '…', type: 'props de Bouton', role: '`compact`, `occupe`, `disabled`, `aria-label`, `class`.' },
    ],
    exemple: `<BoutonFichier compact accept="image/*" onfichiers={([image]) => envoyer(image)}>Changer la photo</BoutonFichier>
<BoutonFichier label="Joindre des fichiers" multiple onfichiers={ajouter} />`,
  },
  {
    nom: 'BarreActions',
    famille: 'Actions',
    resume: 'Barre collée en bas de la zone qui défile : le bouton qui termine reste visible, au-dessus du clavier du téléphone.',
    remplace: '`.perm-barre.acc-barre` de l’éditeur de rôle, `.ssp-save` des paramètres du serveur, `.actions` des rôles d’un serveur.',
    props: [
      { nom: 'children', type: 'Snippet', role: 'Les boutons, le principal en dernier (`Bouton` sans variante).' },
      { nom: 'message', type: 'string', defaut: `''`, role: 'Ce qui attend, lu à voix haute quand il change : « 2 modifications ».' },
      { nom: 'active', type: 'boolean', defaut: 'true', role: 'Barre sombre et bouton principal rose : quelque chose est à enregistrer. `false` : barre claire, au repos.' },
    ],
    exemple: `<form class="formulaire">
  …
  <BarreActions active={modifie} message={modifie ? 'Modifications non enregistrées' : ''}>
    <Bouton variante="contour" disabled={!modifie} onclick={annuler}>Annuler</Bouton>
    <Bouton type="submit" disabled={!modifie}>Enregistrer</Bouton>
  </BarreActions>
</form>`,
    accessibilite: 'La mettre en dernier dans l’élément qui défile (`overflow-y: auto`) ou dans son contenu direct, sans parent en `overflow: hidden` entre les deux : elle s’arrête à la marge intérieure basse de cet élément. Dans une fenêtre `Modal`, ne pas s’en servir : une rangée `.v-actions` en dernier y est déjà collée en bas.',
  },
  {
    nom: 'Interrupteur',
    famille: 'Saisie',
    resume: 'Interrupteur fin et rose, avec son libellé : pour allumer ou éteindre un réglage. Une case à cocher sert à choisir plusieurs éléments dans une liste.',
    remplace: 'Les quatre lignes `label.plbls-toggle > input + piste + texte` copiées dans chaque écran de réglages.',
    props: [
      { nom: 'checked', type: 'boolean', defaut: 'false', role: 'État, liable (`bind:checked`).' },
      { nom: 'onchange', type: '(coche: boolean, champ: HTMLInputElement) => void', role: 'Appelé après chaque bascule, avec le nouvel état et la case (pour la remettre à l’état précédent si l’action échoue).' },
      { nom: 'children', type: 'Snippet', role: 'Libellé.' },
      { nom: 'texteAvant', type: 'boolean', defaut: 'false', role: 'Place le libellé avant l’interrupteur.' },
      { nom: 'classeTexte', type: 'string', role: 'Classe du `<span>` du libellé.' },
      { nom: 'avant', type: 'Snippet', role: 'Contenu placé en tête du `<label>` (médaille, vignette).' },
      { nom: 'class', type: 'string', role: 'Classe du `<label>`.' },
      { nom: '…', type: 'HTMLInputAttributes', role: '`disabled`, `name`, `aria-describedby`… (posés sur la case).' },
    ],
    exemple: `<Interrupteur bind:checked={prefs.showPreviews} onchange={() => prefs.save()}>Aperçu des liens</Interrupteur>`,
  },
  {
    nom: 'ChampRecherche',
    famille: 'Saisie',
    resume: 'Champ de recherche avec loupe, bouton d’effacement et attente de fin de frappe.',
    remplace: '`.film-search`, `.grf-recherche`, `.tir-champ`, `.voy-recherche`, `.gifp-search`, `.p-cherche`, `.members-filtre`, `.acc-cherche`, `.perm-filter`, et les minuteries de recherche recopiées.',
    props: [
      { nom: 'valeur', type: 'string', defaut: `''`, role: 'Texte, liable (`bind:valeur`).' },
      { nom: 'label', type: 'string', role: 'Nom accessible, et texte indicatif si `placeholder` est absent.' },
      { nom: 'delai', type: 'number', defaut: '0', role: 'Attente (ms) après la dernière frappe avant `onrecherche`.' },
      { nom: 'onrecherche', type: '(valeur: string) => void', role: 'Recherche à lancer (après `delai`).' },
      { nom: 'oninput', type: '(valeur: string) => void', role: 'Chaque frappe, sans attente.' },
      { nom: 'effacable', type: 'boolean', defaut: 'true', role: 'Bouton « Effacer la recherche » quand le champ n’est pas vide.' },
      { nom: 'arrondi', type: 'boolean', defaut: 'false', role: 'Champ en pilule (en-têtes de section).' },
      { nom: 'element', type: 'HTMLInputElement', role: 'Liable (`bind:element`) pour donner le focus.' },
      { nom: '…', type: 'HTMLInputAttributes', role: '`placeholder`, `autofocus`, `onkeydown`, `class` (sur le conteneur)…' },
    ],
    exemple: `<ChampRecherche label="Rechercher un film" bind:valeur={q} delai={300} onrecherche={chercher} />`,
    accessibilite: 'Le champ est de type `search` (rôle `searchbox`) ; le bouton d’effacement rend le focus au champ.',
  },
  {
    nom: 'ChoixPersonne',
    famille: 'Saisie',
    resume: 'Choisir une ou plusieurs personnes (ou un salon) : photo, nom affiché, pseudo en petit, et un champ qui filtre sans se soucier des accents ni des majuscules.',
    remplace: 'Les `<select>` de membres, les champs « adresse e-mail » et les listes de conversations recopiées. Dans Estompe, passer par `components/ChoixDestinataire.svelte`, qui fournit les personnes et leur photo.',
    props: [
      { nom: 'gens', type: '{ cle, nom, pseudo?, detail?, groupe?, mots? }[]', role: 'Personnes proposées, dans l’ordre voulu (les derniers contacts d’abord). `groupe` : titre au-dessus des lignes qui se suivent. `mots` : texte cherché sans être affiché.' },
      { nom: 'photo', type: 'Snippet<[personne]>', role: 'Photo de la ligne, fournie par l’app.' },
      { nom: 'label', type: 'string', role: 'Nom accessible du champ et de la liste.' },
      { nom: 'placeholder', type: 'string', defaut: `'Nom ou pseudo'`, role: 'Texte indicatif.' },
      { nom: 'choix', type: 'string[]', defaut: '[]', role: 'Clés choisies, liable (`bind:choix`). Sans `multiple`, le choix est oublié dès que le texte tapé le fait sortir de la liste : on n’agit jamais sur une ligne qu’on ne voit plus.' },
      { nom: 'multiple', type: 'boolean', defaut: 'false', role: 'Plusieurs personnes : toucher ajoute ou retire, les noms choisis se lisent sous le champ.' },
      { nom: 'onchoix', type: '(personne) => void', role: 'Appelé à chaque choix, pour agir tout de suite.' },
      { nom: 'action', type: 'string', role: 'Mot affiché au bout de chaque ligne quand la toucher agit (« Envoyer », « Ajouter »).' },
      { nom: 'occupe', type: 'string', role: 'Clé de la ligne en cours : la liste attend.' },
      { nom: 'desactive', type: 'boolean', defaut: 'false', role: 'Aucun choix possible.' },
      { nom: 'recherche', type: 'string', defaut: `''`, role: 'Texte du champ, liable.' },
      { nom: 'filtrer', type: 'boolean', defaut: 'true', role: '`false` quand le serveur a déjà cherché.' },
      { nom: 'vide / introuvable', type: 'string', role: 'Phrase sans personne à proposer, et phrase quand le texte ne donne rien.' },
      { nom: 'element', type: 'HTMLInputElement', role: 'Liable (`bind:element`) pour donner le focus.' },
      { nom: '…', type: '`id`, `autofocus`, `maxlength`', role: 'Transmis au champ.' },
    ],
    exemple: `<ChoixPersonne label="Nouveau propriétaire" gens={membres} bind:choix>
  {#snippet photo(p)}<Avatar pseudo={p.nom} userId={p.cle} size="sm" />{/snippet}
</ChoixPersonne>`,
    accessibilite: 'Le focus reste dans le champ (`aria-activedescendant`) : flèches et Page haut/bas pour parcourir, Entrée pour choisir, Échap pour vider le texte puis fermer la fenêtre. Liste `listbox`, `aria-multiselectable` si `multiple`. Lignes de 48 px.',
  },
  {
    nom: 'ChampDate',
    famille: 'Saisie',
    resume: 'Champ de date, de date et heure ou d’heure avec calendrier dessiné (même format de valeur que l’`<input>` natif).',
    remplace: '`<input type="date|datetime-local|time">`, dont le calendrier système ne se stylise pas.',
    props: [
      { nom: 'value', type: 'string', defaut: `''`, role: 'Valeur ISO (`2026-12-07`, `2026-12-07T18:30`, `18:30`), liable.' },
      { nom: 'type', type: `'date' \\| 'datetime-local' \\| 'time'`, defaut: `'date'`, role: 'Nature de la valeur.' },
      { nom: 'label', type: 'string', role: 'Nom accessible.' },
      { nom: 'min / max', type: 'string', role: 'Bornes (même format que `value`).' },
      { nom: 'pas', type: 'number', defaut: '5', role: 'Pas des minutes proposées.' },
      { nom: 'format', type: '(valeur: string) => string', role: 'Affichage personnalisé de la valeur.' },
      { nom: 'onchange', type: '(valeur: string) => void', role: 'Après chaque choix.' },
      { nom: 'id, required, disabled, placeholder, class', type: '—', role: 'Comme un champ natif.' },
    ],
    exemple: `<ChampDate type="datetime-local" label="Début" bind:value={debut} min={maintenant} />`,
  },
  {
    nom: 'EntetePage',
    famille: 'Navigation',
    resume: 'Bande du haut d’une page : menu, retour, nom de la page, puis la recherche et l’action principale, toujours aux mêmes places.',
    remplace: '`.main-head`, `.svc`, `.grf-barre`, `.pel-barre`, `.tir-tete`, `.voy-tete`, `.sab-tete`, `.film-filters-title` et les autres titres posés sous la bande.',
    props: [
      { nom: 'titre', type: 'string', role: 'Nom de la page, dans le seul `h1`. Deux lignes au plus ; le toucher le montre en entier.' },
      { nom: 'onmenu', type: '() => void', role: 'Ouvre le menu : le bouton se montre sous 900 px.' },
      { nom: 'nonLus', type: 'number', role: 'Messages non lus, en pastille sur le bouton du menu.' },
      { nom: 'retour', type: '{ label: string; href?: string; vers?: string; onclick?: () => void }', role: 'Flèche vers la page du dessus, pour une fiche ou un album. `vers` : une autre adresse d’où l’on peut venir.' },
      { nom: 'detail', type: 'string \\| Snippet', role: 'Une ligne sous le titre : un nombre, un état.' },
      { nom: 'outils', type: 'Snippet', role: 'Actions secondaires, avant la recherche.' },
      { nom: 'recherche', type: 'RechercheEntete \\| RechercheOuvrir', role: 'Champ de la page (props de `ChampRecherche`, plus `onfermer`), ou `{ label, raccourci, ouvrir }` pour un bouton qui ouvre une autre recherche.' },
      { nom: 'action', type: 'Snippet', role: 'Un seul `Bouton`, l’action principale : à droite sur ordinateur, dans une barre en bas sous 720 px.' },
    ],
    exemple: `<EntetePage titre="Albums" onmenu={ouvrirMenu} recherche={{ label: 'Rechercher dans tes photos', valeur: q, oninput: chercher }}>
  {#snippet action()}<Bouton icone="plus" onclick={nouvelAlbum}>Nouvel album</Bouton>{/snippet}
</EntetePage>`,
    accessibilite: 'Un seul `h1` par page. Le titre se lit en entier d’abord ; quand il ne reste plus 160 px pour le champ, une loupe le remplace, l’ouvre dans la bande et lui donne le focus ; Échap, Retour et la flèche le ferment et rendent le focus. Son parent doit être une colonne flex dont la zone du milieu défile : la barre du bas prend sa place dans la page et ne recouvre rien.',
  },
  {
    nom: 'PanneauReglages',
    famille: 'Navigation',
    resume: 'Coquille des réglages : la liste des pages à gauche, la page à droite ; sous 700 px, la liste puis une page en plein écran.',
    remplace: 'Les menus latéraux et les en-têtes écrits à la main des réglages personnels et de ceux d’un serveur.',
    props: [
      { nom: 'titre', type: 'string', role: 'Nom des réglages, au-dessus de la liste et sur le retour du téléphone.' },
      { nom: 'role', type: `'dialog' \\| 'region'`, defaut: `'dialog'`, role: 'Rôle de l’ensemble, nommé par `titre`.' },
      { nom: 'pages', type: 'PageReglages[]', role: '`{ id, label, icone, badge?, detail? }`.' },
      { nom: 'courante', type: 'string', role: 'Page montrée.' },
      { nom: 'enPage', type: 'boolean', role: 'Sous 700 px : la page plutôt que la liste.' },
      { nom: 'titrePage', type: 'string', role: 'Titre de la page, dans le seul `h1`.' },
      { nom: 'onchoisir', type: '(id: string) => void', role: 'Une page est choisie.' },
      { nom: 'onliste', type: '() => void', role: 'Retour à la liste (téléphone).' },
      { nom: 'onfermer', type: '() => void', role: 'Croix, « Fermer » et Échap.' },
      { nom: 'labelFermer', type: 'string', defaut: `'Fermer les paramètres'`, role: 'Nom de la croix de la liste.' },
      { nom: 'plein', type: 'boolean', defaut: 'false', role: 'La page occupe toute la zone et gère elle-même son défilement.' },
      { nom: 'defile', type: 'Action', role: 'Action posée sur la zone qui défile.' },
      { nom: 'avant', type: 'Snippet', role: 'Au-dessus de la liste : recherche, nom du serveur.' },
      { nom: 'suite', type: 'Snippet', role: 'À la suite des pages : résultats d’ailleurs.' },
      { nom: 'pied', type: 'Snippet', role: 'En bas de la liste.' },
      { nom: 'note', type: 'Snippet', role: 'Une ligne à droite du titre, sur ordinateur.' },
      { nom: 'barre', type: 'Snippet', role: 'Sous la page, sans la recouvrir : « Modifications non enregistrées ».' },
      { nom: 'children', type: 'Snippet', role: 'La page.' },
    ],
    exemple: `<PanneauReglages titre="Paramètres" {pages} {courante} enPage={!!section} titrePage="Compte" onchoisir={aller} onliste={retour} onfermer={fermer}>
  <Interrupteur bind:checked={actif}>Aperçu des liens</Interrupteur>
</PanneauReglages>`,
    accessibilite: 'Prend le focus à l’ouverture. Échap ferme, sauf depuis une recherche remplie ou sous une fenêtre ouverte. Sous 480 px, le retour et « Fermer » ne montrent que leur dessin et gardent leur nom.',
  },
  {
    nom: 'Segments',
    famille: 'Navigation',
    resume: 'Choix d’une valeur parmi quelques options : contrôle segmenté, onglets, puces ou liens, avec la sémantique ARIA du mode.',
    remplace: 'Les `<div class="v-seg">` écrits à la main (une trentaine), `.v-tabs`, `.src-tabs`, `.voy-segment`, `.rg-filtres`, `.svc-onglet`, les puces `v-chip` + `aria-pressed` utilisées comme choix.',
    props: [
      { nom: 'options', type: 'OptionSegment<T>[]', role: '`{ valeur, label, icone?, compte?, titre?, desactive?, href? }`.' },
      { nom: 'valeur', type: 'T', role: 'Valeur choisie, liable (`bind:valeur`).' },
      { nom: 'label', type: 'string', role: 'Nom accessible du groupe.' },
      { nom: 'mode', type: `'pressions' \\| 'onglets' \\| 'radios' \\| 'liens'`, defaut: `'pressions'`, role: 'Boutons `aria-pressed`, onglets `role=tab` (flèches), radios `role=radio` (flèches), ou liens `aria-current`.' },
      { nom: 'apparence', type: `'segment' \\| 'onglets' \\| 'puces'`, defaut: `'segment'`, role: 'Pilule grise (`v-seg`), soulignés (`v-tabs`) ou puces (`v-chip`).' },
      { nom: 'id', type: 'string', role: 'Préfixe des `id` des boutons (`<id>-<valeur>`), pour `aria-labelledby`.' },
      { nom: 'controle', type: 'string', role: 'Id du panneau commandé par les onglets (`aria-controls`, mode `onglets`).' },
      { nom: 'onchange', type: '(valeur: T) => void', role: 'Après un changement de choix.' },
    ],
    exemple: `<Segments label="Période" bind:valeur={periode} options={[{ valeur: 'semaine', label: 'Semaine' }, { valeur: 'mois', label: 'Mois' }]} />
<Segments label="Rubriques" mode="onglets" bind:valeur={onglet} options={onglets} />`,
    accessibilite: 'En `onglets` et `radios`, seule l’option choisie est dans l’ordre de tabulation ; flèches, Début et Fin déplacent le choix.',
  },
  {
    nom: 'Alerte',
    famille: 'Retour',
    resume: 'Message posé dans la page : information, succès, attention ou erreur, avec icône et action facultative.',
    remplace: '`.v-alert` et `.plbls-alert` écrits à la main, les `<p role="alert">` à classe locale (`.cc-err`, `.p-erreur`, `.vn-err`…), les blocs « erreur + Réessayer ».',
    props: [
      { nom: 'ton', type: `'info' \\| 'ok' \\| 'attention' \\| 'danger'`, defaut: `'info'`, role: 'Couleur et icône par défaut.' },
      { nom: 'icone', type: 'IconName \\| false', role: 'Autre icône, ou `false` pour aucune.' },
      { nom: 'titre', type: 'string', role: 'Titre en gras au-dessus du texte.' },
      { nom: 'children', type: 'Snippet', role: 'Texte.' },
      { nom: 'action', type: 'Snippet', role: 'Bouton à droite (« Réessayer »).' },
    ],
    exemple: `<Alerte ton="danger">Impossible de charger l’historique.
  {#snippet action()}<Bouton variante="lien" compact onclick={reessayer}>Réessayer</Bouton>{/snippet}
</Alerte>`,
    accessibilite: '`danger` pose `role="alert"` (annoncé tout de suite), les autres tons `role="status"`.',
  },
  {
    nom: 'Annonce',
    famille: 'Retour',
    resume: 'Une nouvelle sur une seule ligne de 44 px, au bas d’un menu : on la touche pour en savoir plus, ou on l’écarte.',
    remplace: '`.maj` de `UpdateNotice` et `.nvn` de `NouveautesNotice`.',
    props: [
      { nom: 'icone', type: 'IconName', role: 'Icône au début de la ligne.' },
      { nom: 'children', type: 'Snippet', role: 'Texte, coupé s’il dépasse : l’essentiel d’abord.' },
      { nom: 'onclick', type: '() => void', role: 'Le texte devient un bouton.' },
      { nom: 'action', type: 'Snippet', role: 'Un seul bouton compact, à droite.' },
      { nom: 'onecarter', type: '() => void', role: 'Montre la croix. Retenir ce qui a été écarté est à la charge de l’appelant.' },
      { nom: 'labelEcarter', type: 'string', defaut: `'Écarter cette annonce'`, role: 'Nom accessible de la croix.' },
    ],
    exemple: `<Annonce icone="etincelle" onclick={ouvrirLaNote} onecarter={ecarter}>Nouveautés : <strong>La recherche va plus vite</strong></Annonce>`,
    accessibilite: 'Posée en `role="status"` : lue quand elle arrive, sans prendre le focus.',
  },
  {
    nom: 'Attente',
    famille: 'Retour',
    resume: 'Tout ce qui se passe entre « je lis » et « voilà » : j’attends, c’est long au bout de dix secondes, en panne. En panne, il redemande tout seul toutes les dix secondes et au retour dans l’app. Règles : une liste pas encore lue vaut `null`, jamais `[]`, et `EtatVide` ne s’affiche qu’après une lecture réussie ; une seule balise `Attente` pour l’attente et la panne ; ce qui est déjà affiché le reste quand une relecture rate ; un refus définitif (introuvable, pas le droit) se dit avec `EtatVide` ou `Alerte`, sans réessayer.',
    remplace: '`{#if erreur}<Alerte>… Réessayer{:else}<Loader />`, `EtatVide icone="alerte"` pour une lecture ratée, les écrans « Le service ne répond pas » locaux.',
    props: [
      { nom: 'reessayer', type: '() => unknown', role: 'Relit la donnée. **Rendre la promesse** : tant qu’elle court, la panne reste affichée et aucun autre essai ne part.' },
      { nom: 'erreur', type: 'string \\| boolean \\| null', role: 'Pourquoi la lecture a raté. Vide : la lecture est en cours. `true` : phrase par défaut.' },
      { nom: 'texte', type: 'string', defaut: `'Chargement…'`, role: 'Ce qu’on attend, sous le logo animé.' },
      { nom: 'titre', type: 'string', role: 'Ce qui est en panne (« Tirelire ne répond pas »). Avec un titre, l’attente prend toute la page ; sans titre, elle tient dans une liste.' },
      { nom: 'children', type: 'Snippet', role: 'Dessin d’attente à la place du logo, par exemple un `Squelette`.' },
      { nom: 'action', type: 'Snippet', role: 'Autre bouton à côté de « Réessayer », en panne seulement.' },
    ],
    exemple: `<script lang="ts">
  let notes = $state<Note[] | null>(null)
  let erreur = $state('')

  async function lire() {
    try { notes = await api.notes(); erreur = '' }
    catch (e) { erreur = messageOf(e, 'Impossible de lire tes notes.') }
  }
  void lire()
</script>

{#if !notes}
  <Attente texte="Chargement des notes…" {erreur} reessayer={lire} />
{:else if !notes.length}
  <EtatVide titre="Ta première note" />
{:else}
  …
{/if}

<Attente titre="Tirelire ne répond pas" texte="Ouverture de Tirelire…" {erreur} reessayer={lire} />`,
    accessibilite: 'La panne est annoncée tout de suite (`role="alert"`), l’attente et « C’est plus long que d’habitude. » poliment (`role="status"`).',
  },
  {
    nom: 'EtatVide',
    famille: 'Retour',
    resume: 'Ce qu’affiche une liste ou une page sans contenu.',
    remplace: '`<div class="v-empty"><Icon … size={28} /><p class="v-note">` (une quarantaine), `.sab-vide`, `.grf-vide`, `.pins-empty`, `.edit-att-empty`, `.perm-vide`, `.members-vide`, `.side-vide`.',
    props: [
      { nom: 'icone', type: 'IconName', role: 'Icône (28 px).' },
      { nom: 'titre', type: 'string', role: 'Titre court.' },
      { nom: 'texte', type: 'string', role: 'Texte, si `children` est absent.' },
      { nom: 'discret', type: 'boolean', defaut: 'false', role: 'Simple note grise, sans cadre (dans une liste étroite).' },
      { nom: 'children', type: 'Snippet', role: 'Texte riche.' },
      { nom: 'action', type: 'Snippet', role: 'Bouton sous le texte.' },
    ],
    exemple: `<EtatVide icone="film" texte="Aucun film pour ces filtres." />
<EtatVide discret>Aucune conversation.</EtatVide>`,
  },
  {
    nom: 'Loader',
    famille: 'Retour',
    resume: 'Indicateur de chargement (logo animé) qui n’apparaît qu’après 300 ms, pour ne pas clignoter.',
    remplace: '« Chargement… » écrit en texte, `.plbls-spinner`.',
    props: [
      { nom: 'size', type: `'sm' \\| 'md' \\| 'lg'`, defaut: `'md'`, role: '20, 40 ou 96 px.' },
      { nom: 'label', type: 'string', defaut: `'Chargement'`, role: 'Nom accessible.' },
      { nom: 'text', type: 'string', role: 'Texte visible sous le logo.' },
    ],
    exemple: `{#if chargement}<Loader text="Chargement des titres" />{/if}`,
  },
  {
    nom: 'Squelette',
    famille: 'Retour',
    resume: 'Formes grises au reflet animé qui tiennent la place d’un contenu en cours de chargement (lignes de texte, vignette, avatar).',
    remplace: 'Un `Loader` au milieu d’une liste ou d’une grille dont on connaît déjà la forme.',
    props: [
      { nom: 'forme', type: `'ligne' \\| 'bloc' \\| 'rond'`, defaut: `'ligne'`, role: 'Ligne de texte, bloc (vignette, carte) ou rond (avatar).' },
      { nom: 'nombre', type: 'number', defaut: '1', role: 'Nombre de formes empilées ; la dernière ligne d’un paragraphe est plus courte.' },
      { nom: 'largeur', type: 'string', role: 'Largeur CSS de chaque forme (100 % par défaut, 40 px pour un rond).' },
      { nom: 'hauteur', type: 'string', role: 'Hauteur CSS de chaque forme.' },
      { nom: 'label', type: 'string', role: 'Nom accessible (`role="status"`). Sans lui, le squelette est décoratif (`aria-hidden`) : en mettre un seul par zone qui charge.' },
    ],
    exemple: `{#if chargement}<Squelette forme="ligne" nombre={3} label="Chargement des messages" />{/if}`,
  },
  {
    nom: 'Progression',
    famille: 'Retour',
    resume: 'Barre de progression (`v-prog`) avec sa sémantique `progressbar`.',
    remplace: '`.v-prog > i[style:width]`, `.adm-jauge`, `.rg-barre`, `.sab-prog`, `.film-bar`.',
    props: [
      { nom: 'valeur', type: 'number', defaut: '0', role: 'Valeur courante.' },
      { nom: 'max', type: 'number', defaut: '100', role: 'Valeur pleine.' },
      { nom: 'label', type: 'string', role: 'Nom accessible. Sans lui, la barre est décorative (`aria-hidden`) : le texte voisin dit déjà l’avancement.' },
      { nom: 'texte', type: 'string', role: 'Valeur lue (`aria-valuetext`), ex. « 3,2 Go sur 10 Go ».' },
      { nom: 'ton', type: `'encre' \\| 'rose' \\| 'danger'`, defaut: `'encre'`, role: 'Couleur du remplissage.' },
      { nom: 'seuilDanger', type: 'number', role: 'Part (0 à 1) à partir de laquelle la barre passe au rouge.' },
      { nom: 'indetermine', type: 'boolean', defaut: 'false', role: 'Total inconnu : barre pleine estompée, sans valeur annoncée.' },
    ],
    exemple: `<Progression label="Stockage utilisé" valeur={utilise} max={quota} seuilDanger={0.9} />`,
  },
  {
    nom: 'Courbes',
    famille: 'Affichage',
    resume: 'Une ou plusieurs courbes dans le temps, sur une seule échelle. Les valeurs du point visé (souris, doigt ou flèches du clavier), à défaut les dernières, se lisent dans la légende.',
    props: [
      { nom: 'label', type: 'string', role: 'Nom accessible du graphique.' },
      { nom: 'instants', type: 'number[]', role: 'Date de chaque point, en millisecondes, dans l’ordre.' },
      { nom: 'series', type: 'SerieCourbe[]', role: '`{ nom, valeurs }` : une valeur par instant, `null` si elle manque. Quatre couleurs, puis des tirets.' },
      { nom: 'debut', type: 'number', role: 'Début de l’axe du temps.' },
      { nom: 'fin', type: 'number', role: 'Fin de l’axe du temps.' },
      { nom: 'ecart', type: 'number', role: 'Écart (ms) au-delà duquel deux points ne sont plus reliés.' },
      { nom: 'formater', type: '(valeur: number) => string', role: 'Écrit une valeur avec son unité.' },
      { nom: 'dater', type: '(instant: number) => string', role: 'Écrit la date du point lu.' },
      { nom: 'daterAxe', type: '(instant: number) => string', defaut: '`dater`', role: 'Écrit une date sous l’axe, en plus court.' },
      { nom: 'pasMin', type: 'number', defaut: '1', role: 'Plus petit écart entre deux graduations : évite deux libellés identiques.' },
    ],
    exemple: `<Courbes label="Températures" {instants} {series} {debut} {fin} ecart={600_000} formater={(v) => \`\${v} °C\`} dater={(t) => new Date(t).toLocaleString('fr-FR')} />`,
  },
  {
    nom: 'MiniCourbe',
    famille: 'Affichage',
    resume: 'Petite courbe sans axe, à côté d’une valeur déjà écrite, avec un seuil en pointillés. Décorative (`aria-hidden`) : pour lire des valeurs, `Courbes`.',
    props: [
      { nom: 'instants', type: 'number[]', role: 'Date de chaque point, en millisecondes, dans l’ordre.' },
      { nom: 'valeurs', type: '(number \\| null)[]', role: 'Une valeur par instant, `null` si elle manque.' },
      { nom: 'debut', type: 'number', role: 'Début de l’axe du temps.' },
      { nom: 'fin', type: 'number', role: 'Fin de l’axe du temps.' },
      { nom: 'ecart', type: 'number', role: 'Écart (ms) au-delà duquel deux points ne sont plus reliés.' },
      { nom: 'seuil', type: 'number', role: 'Limite tracée en pointillés.' },
      { nom: 'etendueMin', type: 'number', defaut: '1', role: 'Plus petite étendue de l’échelle : évite de grossir une variation infime.' },
    ],
    exemple: `<MiniCourbe {instants} {valeurs} {debut} {fin} ecart={600_000} seuil={45} />`,
  },
  {
    nom: 'Etiquette',
    famille: 'Affichage',
    resume: 'Petite étiquette de statut (`v-tag`).',
    remplace: '`<span class="v-tag dgr">`, `.sab-etiquette`, `.grf-tag`, `.voy-badge`.',
    props: [
      { nom: 'ton', type: `'neutre' \\| 'ok' \\| 'attention' \\| 'danger' \\| 'info' \\| 'rose' \\| 'encre'`, defaut: `'neutre'`, role: 'Couleur.' },
      { nom: 'icone', type: 'IconName', role: 'Icône (12 px) avant le texte.' },
      { nom: 'titre', type: 'string', role: 'Infobulle.' },
      { nom: 'children', type: 'Snippet', role: 'Texte.' },
    ],
    exemple: `<Etiquette ton="ok">Disponible</Etiquette>`,
  },
  {
    nom: 'Puce',
    famille: 'Affichage',
    resume: 'Pastille arrondie (`v-chip`) : simple, à bascule (avec `onclick`) ou retirable (avec `onretirer`).',
    remplace: 'Les puces retirables `.acc-puce-x`, `.chip-x`, `.pc-x`, `.file-chip-x`, `.edit-att-x`, `.thumb-x`.',
    props: [
      { nom: 'icone', type: 'IconName', role: 'Icône avant le texte.' },
      { nom: 'actif', type: 'boolean', role: 'Choisie (fond rose) ; `aria-pressed` si cliquable.' },
      { nom: 'contour', type: 'boolean', defaut: 'false', role: 'Fond transparent, bordure.' },
      { nom: 'onclick', type: '() => void', role: 'Rend la puce cliquable (bouton à bascule).' },
      { nom: 'onretirer', type: '() => void', role: 'Ajoute le bouton ×.' },
      { nom: 'labelRetirer', type: 'string', defaut: `'Retirer'`, role: 'Nom du bouton × (« Retirer Alice »).' },
      { nom: 'titre', type: 'string', role: 'Infobulle.' },
      { nom: 'children', type: 'Snippet', role: 'Texte.' },
    ],
    exemple: `<Puce onretirer={() => retirer(g)} labelRetirer="Retirer {g.nom}">{g.nom}</Puce>`,
  },
  {
    nom: 'Icon',
    famille: 'Affichage',
    resume: 'Icône du jeu v3 (SVG en ligne, `currentColor`). Les anciens noms (`search`, `pin`…) renvoient vers le jeu v3. Exceptions : `entracte`, `stats`, `comptes`, `notes`, `voyages`, `regie`, `clips`, `administration`, `estompe`, `ia`, `pellicule`, `security`, `aegis`, `grenier`, `vigie`, `sentinelle` et `plbls` sont les logos des services Entracte, Sablier, Tirelire, Griffon (retiré, icône gardée pour les anciennes notes de version), Escale, Régie, de Clips (app Windows), de l’administration d’Estompe, d’Estompe lui-même, de l’IA locale, de Pellicule, de security, d’aegis, de Grenier, de Vigie, de Sentinelle et de plbls, dans leurs propres couleurs ; leur corps bleu nuit suit `--logo-corps` (sinon `--logo-encre`, lavande dans les thèmes sombres), sauf ceux de Pellicule, de security, d’Entracte, d’aegis, de Vigie et de Sentinelle, posés sur leur propre fond clair.',
    props: [
      { nom: 'name', type: 'IconName', role: 'Nom de l’icône (`NOMS_ICONES` les liste).' },
      { nom: 'size', type: 'number', defaut: '18', role: 'Côté en px.' },
    ],
    exemple: `<Icon name="cherche" size={16} />`,
    accessibilite: 'Toujours `aria-hidden` : le nom accessible se pose sur le bouton ou le lien qui contient l’icône.',
  },
  {
    nom: 'LogoChargement',
    famille: 'Affichage',
    resume: 'Logo animé seul, utilisé par `Loader` et par les écrans de démarrage.',
    props: [],
    exemple: `<LogoChargement />`,
  },
  {
    nom: 'Modal',
    famille: 'Surcouches',
    resume: 'Boîte modale (web component `plbls-modal`) : titre, bouton de fermeture, Échap, focus gardé, pied facultatif.',
    remplace: 'Les surcouches écrites à la main et la rangée de boutons de fin redéclarée dans chaque modale (`.acc-actions`, `.imp-actions`, `.rg-actions`, `.grf-actions`…).',
    props: [
      { nom: 'title', type: 'string', role: 'Titre.' },
      { nom: 'wide', type: 'boolean', defaut: 'false', role: 'Version large.' },
      { nom: 'onclose', type: '() => void', role: 'Fermeture (croix, Échap, fond).' },
      { nom: 'children', type: 'Snippet', role: 'Corps.' },
      { nom: 'pied', type: 'Snippet', role: 'Boutons de fin, alignés à droite.' },
    ],
    exemple: `<Modal title="Importer" onclose={fermer}>
  …
  {#snippet pied()}
    <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
    <Bouton occupe={envoi} onclick={importer}>Importer</Bouton>
  {/snippet}
</Modal>`,
  },
  {
    nom: 'ConfirmModal',
    famille: 'Surcouches',
    resume: 'Boîte de confirmation unique de l’app, pilotée par `confirmer()` et `saisir()`. À monter une fois, à la racine.',
    remplace: '`window.confirm`, `alert`, `prompt`, et les « Supprimer ce … ? » construits avec `Modal`.',
    props: [],
    exemple: `if (!(await confirmer({ titre: 'Supprimer ce message ?', action: 'Supprimer', destructif: true }))) return
const nom = await saisir({ titre: 'Renommer', saisie: { label: 'Nom', valeur: ancien } })`,
    accessibilite: 'Destructive : `role="alertdialog"`, focus sur « Annuler ». Sinon focus sur le champ ou sur le bouton de validation ; Entrée valide.',
  },
  {
    nom: 'ContextMenu',
    famille: 'Surcouches',
    resume: 'Menu contextuel unique de l’app, piloté par l’action `ctx` (clic droit, appui long) et `menuFrom` (menu ancré à un bouton). Un appui long sur un écran de 900 px ou moins l’ouvre en panneau, en bas de l’écran. À monter une fois, à la racine.',
    remplace: 'Les menus `v-menu` locaux (`.composer-plus`) et leur gestion d’Échap, du clic extérieur et des flèches.',
    props: [],
    exemple: `<div use:ctx={() => [{ label: 'Copier', run: copier }, { label: 'Volume', curseur: { valeur: 100, min: 0, max: 200, unite: ' %', onchange: regler } }, { label: 'Supprimer', danger: true, sep: true, run: supprimer }]}>…</div>
<BoutonIcone icone="plus" label="Plus" bind:element={bouton} onclick={() => menuFrom(bouton, entrees)} />`,
    accessibilite: 'Flèches haut et bas (entre entrées et curseurs), gauche et droite sur un curseur, Échap rend le focus à l’élément qui a ouvert le menu.',
  },
  {
    nom: 'confirmer · garder · saisir',
    famille: 'Utilitaires',
    resume: '`confirmer(demande)` renvoie `true` si la personne valide ; `saisir(demande)` renvoie le texte saisi ou `null`, et sélectionne une `saisie.valeur` de départ : la frappe la remplace. `garder(message, enregistrer)` demande « Garder tes changements ? » avant de quitter un brouillon et dit si l’on peut partir : `enregistrer` renvoie `true` quand c’est fait ; Échap laisse sur place. `Demande` : `{ titre, message?, action?, refus?, annuler?, destructif?, saisie?: { label, valeur?, exiger?, requis?, verifier? }, case? }`. `requis` rend le champ obligatoire : c’est la phrase affichée tant qu’il est vide. `saisie.verifier(valeur)` fait le travail avant de fermer et rend un texte vide quand c’est bon ; sinon la boîte reste ouverte avec le texte tapé et ce refus sous le champ.',
    props: [],
    exemple: `await confirmer({ titre: 'Supprimer le serveur ?', destructif: true, saisie: { label: 'Nom du serveur', exiger: nom } })
if (modifie && !(await garder('Le rôle « Organisation » a été modifié.', enregistrer))) return`,
  },
  {
    nom: 'ctx · menuFrom',
    famille: 'Utilitaires',
    resume: '`use:ctx={() => MenuItem[]}` ouvre le menu au clic droit (liste vide : menu natif ; le menu natif reste sur les champs et les liens). `menuFrom(el, items, up?)` l’ancre sous (ou au-dessus de) un élément. `MenuItem` : `{ label, run, danger?, sep?, checked? }`, `{ label, curseur: { valeur, min, max, pas?, unite?, onchange }, sep? }` pour un réglage qui laisse le menu ouvert, `{ label, suite: () => MenuItem[] }` pour d’autres entrées à la même place, ou `{ label, rapides: [{ label, texte, run }] }` pour une rangée de boutons. Une entrée peut porter une icône (`icone`), une ligne grise sous son libellé (`aide`), et rester affichée sans effet (`inactif`) quand il faut dire pourquoi l’action manque : `{ label: \'Partager ton écran\', icone: \'ecran\', aide: \'Se fait depuis un ordinateur\', inactif: true, run: () => {} }`.',
    props: [],
    exemple: `menuFrom(bouton, [{ label: 'Paramètres', run: ouvrir }], true)`,
  },
  {
    nom: 'relancer',
    famille: 'Utilitaires',
    resume: '`relancer(essai, delai?)` : refait un essai toutes les dix secondes tant qu’on ne l’arrête pas, jamais deux à la fois, jamais app cachée, et tout de suite au retour dans l’app ou du réseau. `Attente` s’en sert ; à prendre directement pour ce qui ne se voit pas.',
    props: [],
    exemple: `$effect(() => { if (enPanne) return relancer(relire) })`,
  },
  {
    nom: 'pieger · bouclerTab · surcoucheOuverte',
    famille: 'Utilitaires',
    resume: '`use:pieger` met le curseur dans une boîte maison à l’ouverture, y garde la tabulation et rend le curseur à la fermeture (`bouclerTab(e, boite)` pour un gestionnaire existant). `surcoucheOuverte()` dit si une modale, une boîte modale ou un menu est ouvert : un raccourci global (Échap d’un panneau, espace d’un lecteur) ne doit pas agir dessous.',
    remplace: 'Les pièges à focus recopiés (ConfirmModal, ProfileModal, Lightbox) et les `document.querySelector(\'plbls-modal, [aria-modal="true"], [role="menu"]\')` répétés.',
    props: [],
    exemple: `<div role="dialog" aria-modal="true" use:pieger>…</div>
if (e.key === 'Escape' && !surcoucheOuverte()) fermer()`,
  },
  {
    nom: 'fermableParRetour · fermerDerniere · fermerOuvertes · nombreOuvertes · surOuvertes',
    famille: 'Utilitaires',
    resume: '`fermableParRetour(fermer)` inscrit une surcouche ouverte sur la pile du geste retour et rend la fonction qui la retire ; `fermerDerniere()` ferme la dernière inscrite et dit s’il y en avait une. `Modal`, `ConfirmModal` et `ContextMenu` s’inscrivent seuls ; l’app branche le bouton retour (Android) sur `fermerDerniere()`. `fermerOuvertes()` rend la fonction qui ferme tout ce qui est ouvert à cet instant (changement de page), `nombreOuvertes()` compte la pile et `surOuvertes(f)` prévient quand elle change : l’app y accorde l’historique du navigateur.',
    props: [],
    exemple: `$effect(() => { if (ouvert) return fermableParRetour(() => (ouvert = false)) })`,
  },
  {
    nom: 'octets · duree · pluriel',
    famille: 'Utilitaires',
    resume: '`octets(n, base?)` écrit une taille (« 1,5 Ko », « 250 Go », base 1024 ou 1000 pour les disques, chaîne vide si absente). `duree(s)` écrit une durée de média (« 42 s », « 7:05 », « 2 h 05 »). `pluriel(n, mot, pluriel?)` accorde à partir de deux (« 1 200 chevaux »).',
    remplace: '`formatSize` et `formatDuration` de la messagerie, `bytes` d’Entracte et de Régie, `taille` du replay Windows, les `pluriel` écrits dans les composants.',
    props: [],
    exemple: `<span class="v-mono">{octets(fichier.size)} · {duree(video.duree)}</span>
<p>{pluriel(comptes.length, 'compte')}</p>`,
  },
]

export const FICHES: Fiche[] = [...COMPOSANTS, ...CLASSES]
