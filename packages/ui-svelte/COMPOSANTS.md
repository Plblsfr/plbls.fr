# Composants de @plbls/ui-svelte

Fichier généré depuis `doc/fiches.ts` : ne pas le modifier à la main. Après un changement de fiche : `DOC=1 npm test --workspace packages/ui-svelte`.
Les familles « Classes » décrivent le CSS de `@plbls/ui` (`plbls-*`) et du kit (`v-*`) : à utiliser quand aucun composant ne convient.
Chaque composant a une démonstration dans la vitrine (`npm run vitrine --workspace packages/ui-svelte`).

## Sommaire

- **Actions** : [Bouton](#bouton), [BoutonIcone](#boutonicone), [BoutonFichier](#boutonfichier), [BarreActions](#barreactions)
- **Saisie** : [Interrupteur](#interrupteur), [ChampRecherche](#champrecherche), [ChoixPersonne](#choixpersonne), [ChampDate](#champdate)
- **Navigation** : [EntetePage](#entetepage), [PanneauReglages](#panneaureglages), [Segments](#segments)
- **Retour** : [Alerte](#alerte), [Annonce](#annonce), [Attente](#attente), [EtatVide](#etatvide), [Loader](#loader), [Squelette](#squelette), [Progression](#progression)
- **Affichage** : [Courbes](#courbes), [MiniCourbe](#minicourbe), [Etiquette](#etiquette), [Puce](#puce), [Icon](#icon), [LogoChargement](#logochargement)
- **Surcouches** : [Modal](#modal), [ConfirmModal](#confirmmodal), [ContextMenu](#contextmenu)
- **Utilitaires** : [confirmer · garder · saisir](#confirmer--garder--saisir), [ctx · menuFrom](#ctx--menufrom), [relancer](#relancer), [pieger · bouclerTab · surcoucheOuverte](#pieger--bouclertab--surcoucheouverte), [fermableParRetour · fermerDerniere · fermerOuvertes · nombreOuvertes · surOuvertes](#fermableparretour--fermerderniere--fermerouvertes--nombreouvertes--surouvertes), [octets · duree · pluriel](#octets--duree--pluriel)
- **Classes plbls-*** : [plbls-button](#plbls-button), [plbls-field · plbls-input · plbls-textarea · plbls-select](#plbls-field--plbls-input--plbls-textarea--plbls-select), [plbls-checkbox](#plbls-checkbox), [plbls-toggle](#plbls-toggle), [plbls-chip](#plbls-chip), [plbls-tabs](#plbls-tabs), [plbls-otp](#plbls-otp), [plbls-copy-field](#plbls-copy-field), [plbls-dropzone](#plbls-dropzone), [plbls-strength](#plbls-strength), [plbls-navbar](#plbls-navbar), [plbls-sidebar](#plbls-sidebar), [plbls-dropdown](#plbls-dropdown), [plbls-pagination](#plbls-pagination), [plbls-alert](#plbls-alert), [plbls-toast · plbls-toast-pile](#plbls-toast--plbls-toast-pile), [plbls-spinner](#plbls-spinner), [plbls-progress](#plbls-progress), [plbls-empty-state](#plbls-empty-state), [plbls-badge](#plbls-badge), [plbls-status](#plbls-status), [plbls-avatar](#plbls-avatar), [plbls-card](#plbls-card), [plbls-panel](#plbls-panel), [plbls-stat-tile](#plbls-stat-tile), [plbls-file-row](#plbls-file-row), [plbls-table](#plbls-table), [plbls-tag-stack](#plbls-tag-stack), [plbls-project-row](#plbls-project-row), [plbls-hero](#plbls-hero), [plbls-section-header](#plbls-section-header), [plbls-highlight](#plbls-highlight), [plbls-footer](#plbls-footer), [plbls-modal](#plbls-modal), [plbls-tooltip](#plbls-tooltip)
- **Classes v-*** : [v-titre · v-eyebrow · v-lbl · v-note](#v-titre--v-eyebrow--v-lbl--v-note), [v-mute · v-mute2 · v-mono · v-ell · v-sr · v-surl · v-kbd](#v-mute--v-mute2--v-mono--v-ell--v-sr--v-surl--v-kbd), [v-card · v-well · v-hr](#v-card--v-well--v-hr), [v-actions](#v-actions), [v-barre · v-barre-carte · v-barre-message · v-barre-boutons](#v-barre--v-barre-carte--v-barre-message--v-barre-boutons), [v-barre-outils](#v-barre-outils), [v-btn](#v-btn), [v-rose](#v-rose), [v-ib](#v-ib), [v-seg](#v-seg), [v-tabs](#v-tabs), [v-chip](#v-chip), [v-tag](#v-tag), [v-badge](#v-badge), [v-alert](#v-alert), [v-empty](#v-empty), [v-toast](#v-toast), [v-prog](#v-prog), [v-sk](#v-sk), [v-wave](#v-wave), [v-menu · v-mi · v-mh · v-sep](#v-menu--v-mi--v-mh--v-sep), [v-av · v-pr · v-parle](#v-av--v-pr--v-parle), [v-dock](#v-dock), [v-anim-monte · v-anim-fondu · v-anim-trace · v-survol](#v-anim-monte--v-anim-fondu--v-anim-trace--v-survol), [v-voile](#v-voile)

## Actions

### Bouton

Bouton texte du kit (`plbls-button`), avec ses variantes, son état occupé et une icône facultative.

**Remplace** : `<button class="plbls-button …">` écrit à la main, `.v-btn`, `.tir-bouton`, le couple `class:is-busy` + `disabled`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `variante` | `'plein' \| 'contour' \| 'discret' \| 'lien' \| 'rose'` | `'plein'` | Apparence. |
| `danger` | `boolean` | `false` | Action destructrice (rouge). |
| `compact` | `boolean` | `false` | Hauteur réduite (32 px). |
| `bloc` | `boolean` | `false` | Prend toute la largeur. |
| `occupe` | `boolean` | `false` | Travail en cours : désactivé, `aria-busy`, trait animé. |
| `icone` | `IconName` |  | Icône avant le texte. |
| `element` | `HTMLButtonElement` |  | Liable (`bind:element`) pour ancrer un menu. |
| `children` | `Snippet` |  | Texte du bouton. |
| `…` | `HTMLButtonAttributes` |  | `onclick`, `type` (défaut `button`), `disabled`, `title`, `class`… |

```svelte
<Bouton variante="contour" compact onclick={annuler}>Annuler</Bouton>
<Bouton danger occupe={envoi} onclick={supprimer}>Supprimer</Bouton>
```

### BoutonIcone

Bouton carré qui ne montre qu’une icône (`v-ib`). Le nom accessible est obligatoire et sert aussi d’infobulle.

**Remplace** : `.ib`, `.v-ib`, `.tir-ib`, `.lightbox-ib`, `.ed-ib`, `.badge-btn`, `.grf-ib-mini`… et l’oubli de `aria-label`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `icone` | `IconName` |  | Icône affichée. |
| `label` | `string` |  | Nom accessible (`aria-label`) et infobulle (`title`). |
| `raccourci` | `string` |  | Ajouté à l’infobulle : « Fermer (Échap) ». |
| `titre` | `string` |  | Infobulle plus courte que le libellé accessible (« Supprimer » pour « Supprimer la liste »). Par défaut : le libellé. |
| `taille` | `'sm' \| 'md' \| 'lg'` | `'md'` | 30, 36 ou 48 px. |
| `tailleIcone` | `number` |  | Taille de l’icône (15, 18 ou 20 px selon `taille`). |
| `actif` | `boolean` |  | Bouton à bascule : pose `aria-pressed` (fond rose). |
| `nonLus` | `number` | `0` | Messages non lus : une pastille dans le coin, et « 3 messages non lus » ajouté au nom. |
| `element` | `HTMLButtonElement` |  | Liable (`bind:element`). |
| `…` | `HTMLButtonAttributes` |  | `onclick`, `type` (défaut `button`), `disabled`, `class`… |

```svelte
<BoutonIcone icone="x" label="Fermer" raccourci="Échap" onclick={onclose} />
<BoutonIcone icone="gens" label="Membres" actif={ouvert} onclick={basculer} />
```

**Accessibilité** : Sans `actif`, aucun `aria-pressed` n’est posé : un bouton d’action ne se lit pas comme une bascule.

### BoutonFichier

Vrai bouton (`Bouton`, ou `BoutonIcone` sans contenu) qui ouvre le choix de fichier : Tab s’y arrête, Entrée l’ouvre.

**Remplace** : Les `label.plbls-button` et `label.v-ib` posés autour d’un `input type="file" hidden`, que le clavier saute.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `onfichiers` | `(fichiers: File[]) => void` |  | Appelé avec les fichiers choisis, jamais avec une liste vide. Le même fichier peut être choisi deux fois de suite. |
| `accept` | `string` |  | Types proposés (`image/*`, `audio/*`…). À vérifier aussi dans `onfichiers`. |
| `multiple` | `boolean` | `false` | Plusieurs fichiers à la fois. |
| `children` | `Snippet` |  | Texte du bouton. Absent : le bouton n’est qu’une icône. |
| `label` | `string` | `'Choisir un fichier'` | Nom du bouton quand il n’est qu’une icône. |
| `icone` | `IconName` |  | Icône ; le trombone quand le bouton n’est qu’une icône. |
| `variante` | `comme Bouton` | `'contour'` | Variante du bouton avec texte. |
| `…` | `props de Bouton` |  | `compact`, `occupe`, `disabled`, `aria-label`, `class`. |

```svelte
<BoutonFichier compact accept="image/*" onfichiers={([image]) => envoyer(image)}>Changer la photo</BoutonFichier>
<BoutonFichier label="Joindre des fichiers" multiple onfichiers={ajouter} />
```

### BarreActions

Barre collée en bas de la zone qui défile : le bouton qui termine reste visible, au-dessus du clavier du téléphone.

**Remplace** : `.perm-barre.acc-barre` de l’éditeur de rôle, `.ssp-save` des paramètres du serveur, `.actions` des rôles d’un serveur.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `children` | `Snippet` |  | Les boutons, le principal en dernier (`Bouton` sans variante). |
| `message` | `string` | `''` | Ce qui attend, lu à voix haute quand il change : « 2 modifications ». |
| `active` | `boolean` | `true` | Barre sombre et bouton principal rose : quelque chose est à enregistrer. `false` : barre claire, au repos. |

```svelte
<form class="formulaire">
  …
  <BarreActions active={modifie} message={modifie ? 'Modifications non enregistrées' : ''}>
    <Bouton variante="contour" disabled={!modifie} onclick={annuler}>Annuler</Bouton>
    <Bouton type="submit" disabled={!modifie}>Enregistrer</Bouton>
  </BarreActions>
</form>
```

**Accessibilité** : La mettre en dernier dans l’élément qui défile (`overflow-y: auto`) ou dans son contenu direct, sans parent en `overflow: hidden` entre les deux : elle s’arrête à la marge intérieure basse de cet élément. Dans une fenêtre `Modal`, ne pas s’en servir : une rangée `.v-actions` en dernier y est déjà collée en bas.

## Saisie

### Interrupteur

Interrupteur fin et rose, avec son libellé : pour allumer ou éteindre un réglage. Une case à cocher sert à choisir plusieurs éléments dans une liste.

**Remplace** : Les quatre lignes `label.plbls-toggle > input + piste + texte` copiées dans chaque écran de réglages.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `checked` | `boolean` | `false` | État, liable (`bind:checked`). |
| `onchange` | `(coche: boolean, champ: HTMLInputElement) => void` |  | Appelé après chaque bascule, avec le nouvel état et la case (pour la remettre à l’état précédent si l’action échoue). |
| `children` | `Snippet` |  | Libellé. |
| `texteAvant` | `boolean` | `false` | Place le libellé avant l’interrupteur. |
| `classeTexte` | `string` |  | Classe du `<span>` du libellé. |
| `avant` | `Snippet` |  | Contenu placé en tête du `<label>` (médaille, vignette). |
| `class` | `string` |  | Classe du `<label>`. |
| `…` | `HTMLInputAttributes` |  | `disabled`, `name`, `aria-describedby`… (posés sur la case). |

```svelte
<Interrupteur bind:checked={prefs.showPreviews} onchange={() => prefs.save()}>Aperçu des liens</Interrupteur>
```

### ChampRecherche

Champ de recherche avec loupe, bouton d’effacement et attente de fin de frappe.

**Remplace** : `.film-search`, `.grf-recherche`, `.tir-champ`, `.voy-recherche`, `.gifp-search`, `.p-cherche`, `.members-filtre`, `.acc-cherche`, `.perm-filter`, et les minuteries de recherche recopiées.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `valeur` | `string` | `''` | Texte, liable (`bind:valeur`). |
| `label` | `string` |  | Nom accessible, et texte indicatif si `placeholder` est absent. |
| `delai` | `number` | `0` | Attente (ms) après la dernière frappe avant `onrecherche`. |
| `onrecherche` | `(valeur: string) => void` |  | Recherche à lancer (après `delai`). |
| `oninput` | `(valeur: string) => void` |  | Chaque frappe, sans attente. |
| `effacable` | `boolean` | `true` | Bouton « Effacer la recherche » quand le champ n’est pas vide. |
| `arrondi` | `boolean` | `false` | Champ en pilule (en-têtes de section). |
| `element` | `HTMLInputElement` |  | Liable (`bind:element`) pour donner le focus. |
| `…` | `HTMLInputAttributes` |  | `placeholder`, `autofocus`, `onkeydown`, `class` (sur le conteneur)… |

```svelte
<ChampRecherche label="Rechercher un film" bind:valeur={q} delai={300} onrecherche={chercher} />
```

**Accessibilité** : Le champ est de type `search` (rôle `searchbox`) ; le bouton d’effacement rend le focus au champ.

### ChoixPersonne

Choisir une ou plusieurs personnes (ou un salon) : photo, nom affiché, pseudo en petit, et un champ qui filtre sans se soucier des accents ni des majuscules.

**Remplace** : Les `<select>` de membres, les champs « adresse e-mail » et les listes de conversations recopiées. Dans Estompe, passer par `components/ChoixDestinataire.svelte`, qui fournit les personnes et leur photo.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `gens` | `{ cle, nom, pseudo?, detail?, groupe?, mots? }[]` |  | Personnes proposées, dans l’ordre voulu (les derniers contacts d’abord). `groupe` : titre au-dessus des lignes qui se suivent. `mots` : texte cherché sans être affiché. |
| `photo` | `Snippet<[personne]>` |  | Photo de la ligne, fournie par l’app. |
| `label` | `string` |  | Nom accessible du champ et de la liste. |
| `placeholder` | `string` | `'Nom ou pseudo'` | Texte indicatif. |
| `choix` | `string[]` | `[]` | Clés choisies, liable (`bind:choix`). Sans `multiple`, le choix est oublié dès que le texte tapé le fait sortir de la liste : on n’agit jamais sur une ligne qu’on ne voit plus. |
| `multiple` | `boolean` | `false` | Plusieurs personnes : toucher ajoute ou retire, les noms choisis se lisent sous le champ. |
| `onchoix` | `(personne) => void` |  | Appelé à chaque choix, pour agir tout de suite. |
| `action` | `string` |  | Mot affiché au bout de chaque ligne quand la toucher agit (« Envoyer », « Ajouter »). |
| `occupe` | `string` |  | Clé de la ligne en cours : la liste attend. |
| `desactive` | `boolean` | `false` | Aucun choix possible. |
| `recherche` | `string` | `''` | Texte du champ, liable. |
| `filtrer` | `boolean` | `true` | `false` quand le serveur a déjà cherché. |
| `vide / introuvable` | `string` |  | Phrase sans personne à proposer, et phrase quand le texte ne donne rien. |
| `element` | `HTMLInputElement` |  | Liable (`bind:element`) pour donner le focus. |
| `…` | `id`, `autofocus`, `maxlength` |  | Transmis au champ. |

```svelte
<ChoixPersonne label="Nouveau propriétaire" gens={membres} bind:choix>
  {#snippet photo(p)}<Avatar pseudo={p.nom} userId={p.cle} size="sm" />{/snippet}
</ChoixPersonne>
```

**Accessibilité** : Le focus reste dans le champ (`aria-activedescendant`) : flèches et Page haut/bas pour parcourir, Entrée pour choisir, Échap pour vider le texte puis fermer la fenêtre. Liste `listbox`, `aria-multiselectable` si `multiple`. Lignes de 48 px.

### ChampDate

Champ de date, de date et heure ou d’heure avec calendrier dessiné (même format de valeur que l’`<input>` natif).

**Remplace** : `<input type="date|datetime-local|time">`, dont le calendrier système ne se stylise pas.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `value` | `string` | `''` | Valeur ISO (`2026-12-07`, `2026-12-07T18:30`, `18:30`), liable. |
| `type` | `'date' \| 'datetime-local' \| 'time'` | `'date'` | Nature de la valeur. |
| `label` | `string` |  | Nom accessible. |
| `min / max` | `string` |  | Bornes (même format que `value`). |
| `pas` | `number` | `5` | Pas des minutes proposées. |
| `format` | `(valeur: string) => string` |  | Affichage personnalisé de la valeur. |
| `onchange` | `(valeur: string) => void` |  | Après chaque choix. |
| `id, required, disabled, placeholder, class` | `—` |  | Comme un champ natif. |

```svelte
<ChampDate type="datetime-local" label="Début" bind:value={debut} min={maintenant} />
```

## Navigation

### EntetePage

Bande du haut d’une page : menu, retour, nom de la page, puis la recherche et l’action principale, toujours aux mêmes places.

**Remplace** : `.main-head`, `.svc`, `.grf-barre`, `.pel-barre`, `.tir-tete`, `.voy-tete`, `.sab-tete`, `.film-filters-title` et les autres titres posés sous la bande.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `titre` | `string` |  | Nom de la page, dans le seul `h1`. Deux lignes au plus ; le toucher le montre en entier. |
| `onmenu` | `() => void` |  | Ouvre le menu : le bouton se montre sous 900 px. |
| `nonLus` | `number` |  | Messages non lus, en pastille sur le bouton du menu. |
| `retour` | `{ label: string; href?: string; vers?: string; onclick?: () => void }` |  | Flèche vers la page du dessus, pour une fiche ou un album. `vers` : une autre adresse d’où l’on peut venir. |
| `detail` | `string \| Snippet` |  | Une ligne sous le titre : un nombre, un état. |
| `outils` | `Snippet` |  | Actions secondaires, avant la recherche. |
| `recherche` | `RechercheEntete \| RechercheOuvrir` |  | Champ de la page (props de `ChampRecherche`, plus `onfermer`), ou `{ label, raccourci, ouvrir }` pour un bouton qui ouvre une autre recherche. |
| `action` | `Snippet` |  | Un seul `Bouton`, l’action principale : à droite sur ordinateur, dans une barre en bas sous 720 px. |

```svelte
<EntetePage titre="Albums" onmenu={ouvrirMenu} recherche={{ label: 'Rechercher dans tes photos', valeur: q, oninput: chercher }}>
  {#snippet action()}<Bouton icone="plus" onclick={nouvelAlbum}>Nouvel album</Bouton>{/snippet}
</EntetePage>
```

**Accessibilité** : Un seul `h1` par page. Le titre se lit en entier d’abord ; quand il ne reste plus 160 px pour le champ, une loupe le remplace, l’ouvre dans la bande et lui donne le focus ; Échap, Retour et la flèche le ferment et rendent le focus. Son parent doit être une colonne flex dont la zone du milieu défile : la barre du bas prend sa place dans la page et ne recouvre rien.

### PanneauReglages

Coquille des réglages : la liste des pages à gauche, la page à droite ; sous 700 px, la liste puis une page en plein écran.

**Remplace** : Les menus latéraux et les en-têtes écrits à la main des réglages personnels et de ceux d’un serveur.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `titre` | `string` |  | Nom des réglages, au-dessus de la liste et sur le retour du téléphone. |
| `role` | `'dialog' \| 'region'` | `'dialog'` | Rôle de l’ensemble, nommé par `titre`. |
| `pages` | `PageReglages[]` |  | `{ id, label, icone, badge?, detail? }`. |
| `courante` | `string` |  | Page montrée. |
| `enPage` | `boolean` |  | Sous 700 px : la page plutôt que la liste. |
| `titrePage` | `string` |  | Titre de la page, dans le seul `h1`. |
| `onchoisir` | `(id: string) => void` |  | Une page est choisie. |
| `onliste` | `() => void` |  | Retour à la liste (téléphone). |
| `onfermer` | `() => void` |  | Croix, « Fermer » et Échap. |
| `labelFermer` | `string` | `'Fermer les paramètres'` | Nom de la croix de la liste. |
| `plein` | `boolean` | `false` | La page occupe toute la zone et gère elle-même son défilement. |
| `defile` | `Action` |  | Action posée sur la zone qui défile. |
| `avant` | `Snippet` |  | Au-dessus de la liste : recherche, nom du serveur. |
| `suite` | `Snippet` |  | À la suite des pages : résultats d’ailleurs. |
| `pied` | `Snippet` |  | En bas de la liste. |
| `note` | `Snippet` |  | Une ligne à droite du titre, sur ordinateur. |
| `barre` | `Snippet` |  | Sous la page, sans la recouvrir : « Modifications non enregistrées ». |
| `children` | `Snippet` |  | La page. |

```svelte
<PanneauReglages titre="Paramètres" {pages} {courante} enPage={!!section} titrePage="Compte" onchoisir={aller} onliste={retour} onfermer={fermer}>
  <Interrupteur bind:checked={actif}>Aperçu des liens</Interrupteur>
</PanneauReglages>
```

**Accessibilité** : Prend le focus à l’ouverture. Échap ferme, sauf depuis une recherche remplie ou sous une fenêtre ouverte. Sous 480 px, le retour et « Fermer » ne montrent que leur dessin et gardent leur nom.

### Segments

Choix d’une valeur parmi quelques options : contrôle segmenté, onglets, puces ou liens, avec la sémantique ARIA du mode.

**Remplace** : Les `<div class="v-seg">` écrits à la main (une trentaine), `.v-tabs`, `.src-tabs`, `.voy-segment`, `.rg-filtres`, `.svc-onglet`, les puces `v-chip` + `aria-pressed` utilisées comme choix.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `options` | `OptionSegment<T>[]` |  | `{ valeur, label, icone?, compte?, titre?, desactive?, href? }`. |
| `valeur` | `T` |  | Valeur choisie, liable (`bind:valeur`). |
| `label` | `string` |  | Nom accessible du groupe. |
| `mode` | `'pressions' \| 'onglets' \| 'radios' \| 'liens'` | `'pressions'` | Boutons `aria-pressed`, onglets `role=tab` (flèches), radios `role=radio` (flèches), ou liens `aria-current`. |
| `apparence` | `'segment' \| 'onglets' \| 'puces'` | `'segment'` | Pilule grise (`v-seg`), soulignés (`v-tabs`) ou puces (`v-chip`). |
| `id` | `string` |  | Préfixe des `id` des boutons (`<id>-<valeur>`), pour `aria-labelledby`. |
| `controle` | `string` |  | Id du panneau commandé par les onglets (`aria-controls`, mode `onglets`). |
| `onchange` | `(valeur: T) => void` |  | Après un changement de choix. |

```svelte
<Segments label="Période" bind:valeur={periode} options={[{ valeur: 'semaine', label: 'Semaine' }, { valeur: 'mois', label: 'Mois' }]} />
<Segments label="Rubriques" mode="onglets" bind:valeur={onglet} options={onglets} />
```

**Accessibilité** : En `onglets` et `radios`, seule l’option choisie est dans l’ordre de tabulation ; flèches, Début et Fin déplacent le choix.

## Retour

### Alerte

Message posé dans la page : information, succès, attention ou erreur, avec icône et action facultative.

**Remplace** : `.v-alert` et `.plbls-alert` écrits à la main, les `<p role="alert">` à classe locale (`.cc-err`, `.p-erreur`, `.vn-err`…), les blocs « erreur + Réessayer ».

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `ton` | `'info' \| 'ok' \| 'attention' \| 'danger'` | `'info'` | Couleur et icône par défaut. |
| `icone` | `IconName \| false` |  | Autre icône, ou `false` pour aucune. |
| `titre` | `string` |  | Titre en gras au-dessus du texte. |
| `children` | `Snippet` |  | Texte. |
| `action` | `Snippet` |  | Bouton à droite (« Réessayer »). |

```svelte
<Alerte ton="danger">Impossible de charger l’historique.
  {#snippet action()}<Bouton variante="lien" compact onclick={reessayer}>Réessayer</Bouton>{/snippet}
</Alerte>
```

**Accessibilité** : `danger` pose `role="alert"` (annoncé tout de suite), les autres tons `role="status"`.

### Annonce

Une nouvelle sur une seule ligne de 44 px, au bas d’un menu : on la touche pour en savoir plus, ou on l’écarte.

**Remplace** : `.maj` de `UpdateNotice` et `.nvn` de `NouveautesNotice`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `icone` | `IconName` |  | Icône au début de la ligne. |
| `children` | `Snippet` |  | Texte, coupé s’il dépasse : l’essentiel d’abord. |
| `onclick` | `() => void` |  | Le texte devient un bouton. |
| `action` | `Snippet` |  | Un seul bouton compact, à droite. |
| `onecarter` | `() => void` |  | Montre la croix. Retenir ce qui a été écarté est à la charge de l’appelant. |
| `labelEcarter` | `string` | `'Écarter cette annonce'` | Nom accessible de la croix. |

```svelte
<Annonce icone="etincelle" onclick={ouvrirLaNote} onecarter={ecarter}>Nouveautés : <strong>La recherche va plus vite</strong></Annonce>
```

**Accessibilité** : Posée en `role="status"` : lue quand elle arrive, sans prendre le focus.

### Attente

Tout ce qui se passe entre « je lis » et « voilà » : j’attends, c’est long au bout de dix secondes, en panne. En panne, il redemande tout seul toutes les dix secondes et au retour dans l’app. Règles : une liste pas encore lue vaut `null`, jamais `[]`, et `EtatVide` ne s’affiche qu’après une lecture réussie ; une seule balise `Attente` pour l’attente et la panne ; ce qui est déjà affiché le reste quand une relecture rate ; un refus définitif (introuvable, pas le droit) se dit avec `EtatVide` ou `Alerte`, sans réessayer.

**Remplace** : `{#if erreur}<Alerte>… Réessayer{:else}<Loader />`, `EtatVide icone="alerte"` pour une lecture ratée, les écrans « Le service ne répond pas » locaux.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `reessayer` | `() => unknown` |  | Relit la donnée. **Rendre la promesse** : tant qu’elle court, la panne reste affichée et aucun autre essai ne part. |
| `erreur` | `string \| boolean \| null` |  | Pourquoi la lecture a raté. Vide : la lecture est en cours. `true` : phrase par défaut. |
| `texte` | `string` | `'Chargement…'` | Ce qu’on attend, sous le logo animé. |
| `titre` | `string` |  | Ce qui est en panne (« Tirelire ne répond pas »). Avec un titre, l’attente prend toute la page ; sans titre, elle tient dans une liste. |
| `children` | `Snippet` |  | Dessin d’attente à la place du logo, par exemple un `Squelette`. |
| `action` | `Snippet` |  | Autre bouton à côté de « Réessayer », en panne seulement. |

```svelte
<script lang="ts">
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

<Attente titre="Tirelire ne répond pas" texte="Ouverture de Tirelire…" {erreur} reessayer={lire} />
```

**Accessibilité** : La panne est annoncée tout de suite (`role="alert"`), l’attente et « C’est plus long que d’habitude. » poliment (`role="status"`).

### EtatVide

Ce qu’affiche une liste ou une page sans contenu.

**Remplace** : `<div class="v-empty"><Icon … size={28} /><p class="v-note">` (une quarantaine), `.sab-vide`, `.grf-vide`, `.pins-empty`, `.edit-att-empty`, `.perm-vide`, `.members-vide`, `.side-vide`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `icone` | `IconName` |  | Icône (28 px). |
| `titre` | `string` |  | Titre court. |
| `texte` | `string` |  | Texte, si `children` est absent. |
| `discret` | `boolean` | `false` | Simple note grise, sans cadre (dans une liste étroite). |
| `children` | `Snippet` |  | Texte riche. |
| `action` | `Snippet` |  | Bouton sous le texte. |

```svelte
<EtatVide icone="film" texte="Aucun film pour ces filtres." />
<EtatVide discret>Aucune conversation.</EtatVide>
```

### Loader

Indicateur de chargement (logo animé) qui n’apparaît qu’après 300 ms, pour ne pas clignoter.

**Remplace** : « Chargement… » écrit en texte, `.plbls-spinner`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `size` | `'sm' \| 'md' \| 'lg'` | `'md'` | 20, 40 ou 96 px. |
| `label` | `string` | `'Chargement'` | Nom accessible. |
| `text` | `string` |  | Texte visible sous le logo. |

```svelte
{#if chargement}<Loader text="Chargement des titres" />{/if}
```

### Squelette

Formes grises au reflet animé qui tiennent la place d’un contenu en cours de chargement (lignes de texte, vignette, avatar).

**Remplace** : Un `Loader` au milieu d’une liste ou d’une grille dont on connaît déjà la forme.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `forme` | `'ligne' \| 'bloc' \| 'rond'` | `'ligne'` | Ligne de texte, bloc (vignette, carte) ou rond (avatar). |
| `nombre` | `number` | `1` | Nombre de formes empilées ; la dernière ligne d’un paragraphe est plus courte. |
| `largeur` | `string` |  | Largeur CSS de chaque forme (100 % par défaut, 40 px pour un rond). |
| `hauteur` | `string` |  | Hauteur CSS de chaque forme. |
| `label` | `string` |  | Nom accessible (`role="status"`). Sans lui, le squelette est décoratif (`aria-hidden`) : en mettre un seul par zone qui charge. |

```svelte
{#if chargement}<Squelette forme="ligne" nombre={3} label="Chargement des messages" />{/if}
```

### Progression

Barre de progression (`v-prog`) avec sa sémantique `progressbar`.

**Remplace** : `.v-prog > i[style:width]`, `.adm-jauge`, `.rg-barre`, `.sab-prog`, `.film-bar`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `valeur` | `number` | `0` | Valeur courante. |
| `max` | `number` | `100` | Valeur pleine. |
| `label` | `string` |  | Nom accessible. Sans lui, la barre est décorative (`aria-hidden`) : le texte voisin dit déjà l’avancement. |
| `texte` | `string` |  | Valeur lue (`aria-valuetext`), ex. « 3,2 Go sur 10 Go ». |
| `ton` | `'encre' \| 'rose' \| 'danger'` | `'encre'` | Couleur du remplissage. |
| `seuilDanger` | `number` |  | Part (0 à 1) à partir de laquelle la barre passe au rouge. |
| `indetermine` | `boolean` | `false` | Total inconnu : barre pleine estompée, sans valeur annoncée. |

```svelte
<Progression label="Stockage utilisé" valeur={utilise} max={quota} seuilDanger={0.9} />
```

## Affichage

### Courbes

Une ou plusieurs courbes dans le temps, sur une seule échelle. Les valeurs du point visé (souris, doigt ou flèches du clavier), à défaut les dernières, se lisent dans la légende.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `label` | `string` |  | Nom accessible du graphique. |
| `instants` | `number[]` |  | Date de chaque point, en millisecondes, dans l’ordre. |
| `series` | `SerieCourbe[]` |  | `{ nom, valeurs }` : une valeur par instant, `null` si elle manque. Quatre couleurs, puis des tirets. |
| `debut` | `number` |  | Début de l’axe du temps. |
| `fin` | `number` |  | Fin de l’axe du temps. |
| `ecart` | `number` |  | Écart (ms) au-delà duquel deux points ne sont plus reliés. |
| `formater` | `(valeur: number) => string` |  | Écrit une valeur avec son unité. |
| `dater` | `(instant: number) => string` |  | Écrit la date du point lu. |
| `daterAxe` | `(instant: number) => string` | ``dater`` | Écrit une date sous l’axe, en plus court. |
| `pasMin` | `number` | `1` | Plus petit écart entre deux graduations : évite deux libellés identiques. |

```svelte
<Courbes label="Températures" {instants} {series} {debut} {fin} ecart={600_000} formater={(v) => `${v} °C`} dater={(t) => new Date(t).toLocaleString('fr-FR')} />
```

### MiniCourbe

Petite courbe sans axe, à côté d’une valeur déjà écrite, avec un seuil en pointillés. Décorative (`aria-hidden`) : pour lire des valeurs, `Courbes`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `instants` | `number[]` |  | Date de chaque point, en millisecondes, dans l’ordre. |
| `valeurs` | `(number \| null)[]` |  | Une valeur par instant, `null` si elle manque. |
| `debut` | `number` |  | Début de l’axe du temps. |
| `fin` | `number` |  | Fin de l’axe du temps. |
| `ecart` | `number` |  | Écart (ms) au-delà duquel deux points ne sont plus reliés. |
| `seuil` | `number` |  | Limite tracée en pointillés. |
| `etendueMin` | `number` | `1` | Plus petite étendue de l’échelle : évite de grossir une variation infime. |

```svelte
<MiniCourbe {instants} {valeurs} {debut} {fin} ecart={600_000} seuil={45} />
```

### Etiquette

Petite étiquette de statut (`v-tag`).

**Remplace** : `<span class="v-tag dgr">`, `.sab-etiquette`, `.grf-tag`, `.voy-badge`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `ton` | `'neutre' \| 'ok' \| 'attention' \| 'danger' \| 'info' \| 'rose' \| 'encre'` | `'neutre'` | Couleur. |
| `icone` | `IconName` |  | Icône (12 px) avant le texte. |
| `titre` | `string` |  | Infobulle. |
| `children` | `Snippet` |  | Texte. |

```svelte
<Etiquette ton="ok">Disponible</Etiquette>
```

### Puce

Pastille arrondie (`v-chip`) : simple, à bascule (avec `onclick`) ou retirable (avec `onretirer`).

**Remplace** : Les puces retirables `.acc-puce-x`, `.chip-x`, `.pc-x`, `.file-chip-x`, `.edit-att-x`, `.thumb-x`.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `icone` | `IconName` |  | Icône avant le texte. |
| `actif` | `boolean` |  | Choisie (fond rose) ; `aria-pressed` si cliquable. |
| `contour` | `boolean` | `false` | Fond transparent, bordure. |
| `onclick` | `() => void` |  | Rend la puce cliquable (bouton à bascule). |
| `onretirer` | `() => void` |  | Ajoute le bouton ×. |
| `labelRetirer` | `string` | `'Retirer'` | Nom du bouton × (« Retirer Alice »). |
| `titre` | `string` |  | Infobulle. |
| `children` | `Snippet` |  | Texte. |

```svelte
<Puce onretirer={() => retirer(g)} labelRetirer="Retirer {g.nom}">{g.nom}</Puce>
```

### Icon

Icône du jeu v3 (SVG en ligne, `currentColor`). Les anciens noms (`search`, `pin`…) renvoient vers le jeu v3. Exceptions : `entracte`, `stats`, `comptes`, `notes`, `voyages`, `regie`, `clips`, `administration`, `estompe`, `ia`, `pellicule`, `security`, `aegis`, `grenier`, `vigie`, `sentinelle` et `plbls` sont les logos des services Entracte, Sablier, Tirelire, Griffon (retiré, icône gardée pour les anciennes notes de version), Escale, Régie, de Clips (app Windows), de l’administration d’Estompe, d’Estompe lui-même, de l’IA locale, de Pellicule, de security, d’aegis, de Grenier, de Vigie, de Sentinelle et de plbls, dans leurs propres couleurs ; leur corps bleu nuit suit `--logo-corps` (sinon `--logo-encre`, lavande dans les thèmes sombres), sauf ceux de Pellicule, de security, d’Entracte, d’aegis, de Vigie et de Sentinelle, posés sur leur propre fond clair.

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `name` | `IconName` |  | Nom de l’icône (`NOMS_ICONES` les liste). |
| `size` | `number` | `18` | Côté en px. |

```svelte
<Icon name="cherche" size={16} />
```

**Accessibilité** : Toujours `aria-hidden` : le nom accessible se pose sur le bouton ou le lien qui contient l’icône.

### LogoChargement

Logo animé seul, utilisé par `Loader` et par les écrans de démarrage.

```svelte
<LogoChargement />
```

## Surcouches

### Modal

Boîte modale (web component `plbls-modal`) : titre, bouton de fermeture, Échap, focus gardé, pied facultatif.

**Remplace** : Les surcouches écrites à la main et la rangée de boutons de fin redéclarée dans chaque modale (`.acc-actions`, `.imp-actions`, `.rg-actions`, `.grf-actions`…).

| Prop | Type | Défaut | Rôle |
|---|---|---|---|
| `title` | `string` |  | Titre. |
| `wide` | `boolean` | `false` | Version large. |
| `onclose` | `() => void` |  | Fermeture (croix, Échap, fond). |
| `children` | `Snippet` |  | Corps. |
| `pied` | `Snippet` |  | Boutons de fin, alignés à droite. |

```svelte
<Modal title="Importer" onclose={fermer}>
  …
  {#snippet pied()}
    <Bouton variante="contour" onclick={fermer}>Annuler</Bouton>
    <Bouton occupe={envoi} onclick={importer}>Importer</Bouton>
  {/snippet}
</Modal>
```

### ConfirmModal

Boîte de confirmation unique de l’app, pilotée par `confirmer()` et `saisir()`. À monter une fois, à la racine.

**Remplace** : `window.confirm`, `alert`, `prompt`, et les « Supprimer ce … ? » construits avec `Modal`.

```svelte
if (!(await confirmer({ titre: 'Supprimer ce message ?', action: 'Supprimer', destructif: true }))) return
const nom = await saisir({ titre: 'Renommer', saisie: { label: 'Nom', valeur: ancien } })
```

**Accessibilité** : Destructive : `role="alertdialog"`, focus sur « Annuler ». Sinon focus sur le champ ou sur le bouton de validation ; Entrée valide.

### ContextMenu

Menu contextuel unique de l’app, piloté par l’action `ctx` (clic droit, appui long) et `menuFrom` (menu ancré à un bouton). Un appui long sur un écran de 900 px ou moins l’ouvre en panneau, en bas de l’écran. À monter une fois, à la racine.

**Remplace** : Les menus `v-menu` locaux (`.composer-plus`) et leur gestion d’Échap, du clic extérieur et des flèches.

```svelte
<div use:ctx={() => [{ label: 'Copier', run: copier }, { label: 'Volume', curseur: { valeur: 100, min: 0, max: 200, unite: ' %', onchange: regler } }, { label: 'Supprimer', danger: true, sep: true, run: supprimer }]}>…</div>
<BoutonIcone icone="plus" label="Plus" bind:element={bouton} onclick={() => menuFrom(bouton, entrees)} />
```

**Accessibilité** : Flèches haut et bas (entre entrées et curseurs), gauche et droite sur un curseur, Échap rend le focus à l’élément qui a ouvert le menu.

## Utilitaires

### confirmer · garder · saisir

`confirmer(demande)` renvoie `true` si la personne valide ; `saisir(demande)` renvoie le texte saisi ou `null`, et sélectionne une `saisie.valeur` de départ : la frappe la remplace. `garder(message, enregistrer)` demande « Garder tes changements ? » avant de quitter un brouillon et dit si l’on peut partir : `enregistrer` renvoie `true` quand c’est fait ; Échap laisse sur place. `Demande` : `{ titre, message?, action?, refus?, annuler?, destructif?, saisie?: { label, valeur?, exiger?, requis?, verifier? }, case? }`. `requis` rend le champ obligatoire : c’est la phrase affichée tant qu’il est vide. `saisie.verifier(valeur)` fait le travail avant de fermer et rend un texte vide quand c’est bon ; sinon la boîte reste ouverte avec le texte tapé et ce refus sous le champ.

```svelte
await confirmer({ titre: 'Supprimer le serveur ?', destructif: true, saisie: { label: 'Nom du serveur', exiger: nom } })
if (modifie && !(await garder('Le rôle « Organisation » a été modifié.', enregistrer))) return
```

### ctx · menuFrom

`use:ctx={() => MenuItem[]}` ouvre le menu au clic droit (liste vide : menu natif ; le menu natif reste sur les champs et les liens). `menuFrom(el, items, up?)` l’ancre sous (ou au-dessus de) un élément. `MenuItem` : `{ label, run, danger?, sep?, checked? }`, `{ label, curseur: { valeur, min, max, pas?, unite?, onchange }, sep? }` pour un réglage qui laisse le menu ouvert, `{ label, suite: () => MenuItem[] }` pour d’autres entrées à la même place, ou `{ label, rapides: [{ label, texte, run }] }` pour une rangée de boutons. Une entrée peut porter une icône (`icone`), une ligne grise sous son libellé (`aide`), et rester affichée sans effet (`inactif`) quand il faut dire pourquoi l’action manque : `{ label: 'Partager ton écran', icone: 'ecran', aide: 'Se fait depuis un ordinateur', inactif: true, run: () => {} }`.

```svelte
menuFrom(bouton, [{ label: 'Paramètres', run: ouvrir }], true)
```

### relancer

`relancer(essai, delai?)` : refait un essai toutes les dix secondes tant qu’on ne l’arrête pas, jamais deux à la fois, jamais app cachée, et tout de suite au retour dans l’app ou du réseau. `Attente` s’en sert ; à prendre directement pour ce qui ne se voit pas.

```svelte
$effect(() => { if (enPanne) return relancer(relire) })
```

### pieger · bouclerTab · surcoucheOuverte

`use:pieger` met le curseur dans une boîte maison à l’ouverture, y garde la tabulation et rend le curseur à la fermeture (`bouclerTab(e, boite)` pour un gestionnaire existant). `surcoucheOuverte()` dit si une modale, une boîte modale ou un menu est ouvert : un raccourci global (Échap d’un panneau, espace d’un lecteur) ne doit pas agir dessous.

**Remplace** : Les pièges à focus recopiés (ConfirmModal, ProfileModal, Lightbox) et les `document.querySelector('plbls-modal, [aria-modal="true"], [role="menu"]')` répétés.

```svelte
<div role="dialog" aria-modal="true" use:pieger>…</div>
if (e.key === 'Escape' && !surcoucheOuverte()) fermer()
```

### fermableParRetour · fermerDerniere · fermerOuvertes · nombreOuvertes · surOuvertes

`fermableParRetour(fermer)` inscrit une surcouche ouverte sur la pile du geste retour et rend la fonction qui la retire ; `fermerDerniere()` ferme la dernière inscrite et dit s’il y en avait une. `Modal`, `ConfirmModal` et `ContextMenu` s’inscrivent seuls ; l’app branche le bouton retour (Android) sur `fermerDerniere()`. `fermerOuvertes()` rend la fonction qui ferme tout ce qui est ouvert à cet instant (changement de page), `nombreOuvertes()` compte la pile et `surOuvertes(f)` prévient quand elle change : l’app y accorde l’historique du navigateur.

```svelte
$effect(() => { if (ouvert) return fermableParRetour(() => (ouvert = false)) })
```

### octets · duree · pluriel

`octets(n, base?)` écrit une taille (« 1,5 Ko », « 250 Go », base 1024 ou 1000 pour les disques, chaîne vide si absente). `duree(s)` écrit une durée de média (« 42 s », « 7:05 », « 2 h 05 »). `pluriel(n, mot, pluriel?)` accorde à partir de deux (« 1 200 chevaux »).

**Remplace** : `formatSize` et `formatDuration` de la messagerie, `bytes` d’Entracte et de Régie, `taille` du replay Windows, les `pluriel` écrits dans les composants.

```svelte
<span class="v-mono">{octets(fichier.size)} · {duree(video.duree)}</span>
<p>{pluriel(comptes.length, 'compte')}</p>
```

## Classes plbls-*

### plbls-button

Bouton texte. Variantes `--contour`, `--discret`, `--lien`, `v-rose` ; modificateurs `--compact`, `--block`, `--danger`, `is-busy`.

**À préférer** : `Bouton`

```html
<button class="plbls-button" type="button">Plein</button>
<button class="plbls-button plbls-button--contour" type="button">Contour</button>
<button class="plbls-button plbls-button--discret plbls-button--compact" type="button">Discret</button>
```

### plbls-field · plbls-input · plbls-textarea · plbls-select

Champ de formulaire : libellé, saisie, aide ou erreur. États `--error` et `aria-invalid="true"`.

```html
<div class="plbls-field">
  <label class="plbls-field__label" for="classes-nom">Nom</label>
  <input class="plbls-input" id="classes-nom" aria-describedby="classes-aide" placeholder="Camille">
  <span class="plbls-field__aide" id="classes-aide">Visible par tes amis.</span>
</div>
<div class="plbls-field">
  <label class="plbls-field__label" for="classes-jour">Jour</label>
  <select class="plbls-select" id="classes-jour"><option>Samedi</option><option>Dimanche</option></select>
</div>
<div class="plbls-field">
  <label class="plbls-field__label" for="classes-message">Message</label>
  <textarea class="plbls-textarea" id="classes-message" rows="2"></textarea>
</div>
```

### plbls-checkbox

Case à cocher avec son libellé. Une case native sans classe prend déjà le même dessin.

```html
<label class="plbls-checkbox">
  <input class="plbls-checkbox__input" type="checkbox" checked>
  <span class="plbls-checkbox__case" aria-hidden="true"></span>
  <span class="plbls-checkbox__texte">Recevoir les nouveautés</span>
</label>
```

### plbls-toggle

Interrupteur avec son libellé.

**À préférer** : `Interrupteur`

```html
<label class="plbls-toggle">
  <input class="plbls-toggle__input" type="checkbox" role="switch" checked>
  <span class="plbls-toggle__piste" aria-hidden="true"></span>
  <span class="plbls-toggle__texte">Notifications</span>
</label>
```

### plbls-chip

Filtre arrondi. État actif par `is-active` ou `aria-pressed="true"`.

**À préférer** : `Puce`

```html
<button class="plbls-chip" type="button" aria-pressed="true">Photos</button>
<button class="plbls-chip" type="button" aria-pressed="false">Vidéos</button>
```

### plbls-tabs

Onglets en segments.

**À préférer** : `Segments`

```html
<div class="plbls-tabs" role="tablist" aria-label="Compte">
  <button class="plbls-tabs__onglet" type="button" role="tab" aria-selected="true">Profil</button>
  <button class="plbls-tabs__onglet" type="button" role="tab" aria-selected="false">Sécurité</button>
</div>
```

### plbls-otp

Code à usage unique, une case par chiffre. Balise `<plbls-otp-input length="6">` pour la saisie ; `--error` après un code faux.

```html
<div class="plbls-otp">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 1" value="4">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 2" value="2">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 3">
</div>
```

### plbls-copy-field

Valeur en lecture seule à copier. Balise `<plbls-copy-field label value>` pour la copie.

```html
<div class="plbls-copy-field" style="width: 100%">
  <span class="plbls-copy-field__label">Lien d’invitation</span>
  <div class="plbls-copy-field__ligne">
    <input class="plbls-copy-field__valeur" readonly aria-label="Lien d’invitation" value="https://exemple.fr/i/exemple">
    <button class="plbls-copy-field__copier" type="button">Copier</button>
  </div>
</div>
```

### plbls-dropzone

Zone où déposer des fichiers. Balise `<plbls-dropzone accept multiple>` pour le dépôt ; `is-over` au survol.

**À préférer** : `BoutonFichier pour un simple bouton`

```html
<label class="plbls-dropzone">
  <input type="file" class="plbls-dropzone__entree">
  <span class="plbls-dropzone__icone" aria-hidden="true">↑</span>
  <span class="plbls-dropzone__texte">Dépose un fichier ou touche pour choisir</span>
</label>
```

### plbls-strength

Solidité d’un mot de passe. Balise `<plbls-password-strength value>` pour le calcul.

```html
<div class="plbls-strength" style="width: 100%">
  <div class="plbls-strength__barres" role="progressbar" aria-label="Solidité" aria-valuemin="0" aria-valuemax="4" aria-valuenow="2">
    <span class="plbls-strength__barre is-filled"></span><span class="plbls-strength__barre is-filled"></span>
    <span class="plbls-strength__barre"></span><span class="plbls-strength__barre"></span>
  </div>
  <span class="plbls-strength__libelle">Moyen</span>
</div>
```

### plbls-navbar

Barre du haut d’un site : marque et liens.

**À préférer** : `EntetePage dans l’app`

```html
<header class="plbls-navbar">
  <span class="plbls-navbar__marque">plbls</span>
  <nav class="plbls-navbar__liens" aria-label="Exemple de navigation">
    <a class="plbls-navbar__lien is-active" aria-current="page">Accueil</a>
    <a class="plbls-navbar__lien">Projets</a>
  </nav>
</header>
```

### plbls-sidebar

Navigation en colonne, repliée sur téléphone.

```html
<div class="plbls-sidebar is-open">
  <aside class="plbls-sidebar__colonne" style="position: static; height: auto">
    <nav class="plbls-sidebar__liens" aria-label="Exemple de colonne">
      <a class="plbls-sidebar__lien is-active"><span>Pour moi</span><span class="plbls-sidebar__compte">3</span></a>
      <a class="plbls-sidebar__lien"><span>Archives</span></a>
    </nav>
  </aside>
</div>
```

### plbls-dropdown

Menu déroulant. Balise `<plbls-dropdown-menu>` pour l’ouverture.

**À préférer** : `menuFrom`

```html
<div class="plbls-dropdown">
  <div class="plbls-dropdown__menu" role="menu" aria-label="Exemple de menu" style="position: static">
    <button class="plbls-dropdown__item" type="button" role="menuitem">Renommer</button>
    <button class="plbls-dropdown__item plbls-dropdown__item--danger" type="button" role="menuitem">Supprimer</button>
  </div>
</div>
```

### plbls-pagination

Page précédente et suivante. Balise `<plbls-pagination page total>`.

```html
<nav class="plbls-pagination" aria-label="Exemple de pagination">
  <button class="plbls-pagination__fleche" type="button" aria-label="Page précédente">←</button>
  <span class="plbls-pagination__etat">2 / 9</span>
  <button class="plbls-pagination__fleche" type="button" aria-label="Page suivante">→</button>
</nav>
```

### plbls-alert

Message dans la page. Tons `--succes` et `--erreur`.

**À préférer** : `Alerte`

```html
<div class="plbls-alert plbls-alert--succes">
  <p class="plbls-alert__titre">Enregistré</p>
  <div class="plbls-alert__corps">Tes réglages sont à jour.</div>
</div>
```

### plbls-toast · plbls-toast-pile

Message bref en bas de l’écran, empilé dans `plbls-toast-pile`. Balise `<plbls-toast-container>` et `toast`.

```html
<div class="plbls-toast-pile" style="position: static">
  <div class="plbls-toast plbls-toast--succes">
    <span>Message supprimé</span>
    <button class="plbls-toast__action" type="button">Annuler</button>
  </div>
</div>
```

### plbls-spinner

Rond de chargement. Taille `--sm`.

**À préférer** : `Loader`

```html
<span class="plbls-spinner" role="img" aria-label="Chargement"></span>
<span class="plbls-spinner plbls-spinner--sm" role="img" aria-label="Chargement"></span>
```

### plbls-progress

Barre d’avancement avec son en-tête.

**À préférer** : `Progression`

```html
<div class="plbls-progress">
  <div class="plbls-progress__entete"><span>Envoi</span><span>40 %</span></div>
  <div class="plbls-progress__piste" role="progressbar" aria-label="Envoi" aria-valuenow="40" aria-valuemin="0" aria-valuemax="100">
    <div class="plbls-progress__remplissage" style="width: 40%"></div>
  </div>
</div>
```

### plbls-empty-state

Rien à afficher : titre, phrase, action.

**À préférer** : `EtatVide`

```html
<div class="plbls-empty-state"><h3>Aucune photo</h3><p>Ajoute la première.</p></div>
```

### plbls-badge

Petite étiquette. Variantes `--ami` et `--famille`.

**À préférer** : `Etiquette`

```html
<span class="plbls-badge">Moi</span>
<span class="plbls-badge plbls-badge--ami">Ami</span>
<span class="plbls-badge plbls-badge--famille">Famille</span>
```

### plbls-status

État d’un élément. Tons `--accent`, `--positif`, `--negatif`.

**À préférer** : `Etiquette`

```html
<span class="plbls-status">Brouillon</span>
<span class="plbls-status plbls-status--accent">En ligne</span>
<span class="plbls-status plbls-status--positif">Payé</span>
<span class="plbls-status plbls-status--negatif">En retard</span>
```

### plbls-avatar

Photo ou initiales. Tailles `--sm` et `--lg`. Dans Estompe : le composant `Avatar` de l’app.

```html
<span class="plbls-avatar plbls-avatar--sm" role="img" aria-label="Alice">A</span>
<span class="plbls-avatar" role="img" aria-label="Bastien">B</span>
<span class="plbls-avatar plbls-avatar--lg" role="img" aria-label="Chloé">C</span>
```

### plbls-card

Carte cliquable : étiquette, nom, description.

**À préférer** : `v-card pour un simple cadre`

```html
<div class="plbls-card">
  <span class="plbls-badge">Projet</span>
  <h3 class="plbls-card__nom">Album de famille</h3>
  <p class="plbls-card__description">Les photos de l’été, triées par jour.</p>
</div>
```

### plbls-panel

Grand cadre avec un titre.

```html
<section class="plbls-panel" aria-label="Exemple de panneau">
  <h3 class="plbls-panel__titre">Profil</h3>
  <p>Le contenu du panneau.</p>
</section>
```

### plbls-stat-tile

Chiffre et son libellé.

```html
<div class="plbls-stat-tile"><span class="plbls-stat-tile__valeur">42</span><span class="plbls-stat-tile__label">photos</span></div>
```

### plbls-file-row

Ligne d’un fichier joint : nom, taille, suppression.

```html
<div class="plbls-file-row">
  <div class="plbls-file-row__details">
    <span class="plbls-file-row__nom">rapport.pdf</span>
    <span class="plbls-file-row__taille">1,2 Mo</span>
  </div>
  <button class="plbls-file-row__supprimer" type="button" aria-label="Supprimer rapport.pdf">✕</button>
</div>
```

### plbls-table

Tableau. Balise `<plbls-data-table>` pour le tri ; `--cliquable` pour des lignes à ouvrir.

```html
<table class="plbls-table">
  <thead><tr><th scope="col">Nom</th><th scope="col">Taille</th></tr></thead>
  <tbody><tr><td>rapport.pdf</td><td>1,2 Mo</td></tr><tr><td>photo.jpg</td><td>3 Mo</td></tr></tbody>
</table>
```

### plbls-tag-stack

Liste d’étiquettes à la suite.

```html
<ul class="plbls-tag-stack"><li>Rust</li><li>Svelte</li></ul>
```

### plbls-project-row

Ligne d’un projet : nom, description, outils, statut.

```html
<div class="plbls-project-row" style="margin: 0">
  <div class="plbls-project-row__entete"><span class="plbls-project-row__nom">Plbls</span><span class="plbls-badge">Moi</span></div>
  <p class="plbls-project-row__description">Messagerie et services pour la famille.</p>
  <div class="plbls-project-row__stack">Rust <span class="plbls-project-row__sep">—</span> Svelte</div>
  <span class="plbls-project-row__statut">en cours</span>
</div>
```

### plbls-hero

Grand titre d’une page d’accueil de site.

```html
<section class="plbls-hero" aria-label="Exemple d’accueil" style="padding: 0"><h3 class="plbls-hero__titre">On bricole ici</h3><p class="plbls-hero__sous">Des services pour les amis.</p></section>
```

### plbls-section-header

Titre et introduction d’une partie de page.

```html
<header class="plbls-section-header" style="padding: 0"><h2>Projets</h2><p class="plbls-section-header__intro">Ce qui tourne en ce moment.</p></header>
```

### plbls-highlight

Mot surligné de rose.

**À préférer** : `v-surl dans l’app`

```html
<p>Ici, on <span class="plbls-highlight">bricole</span>.</p>
```

### plbls-footer

Pied de page d’un site.

```html
<footer class="plbls-footer" style="margin: 0; padding: 16px 0"><p>plbls <span class="plbls-footer__version">v2</span></p></footer>
```

### plbls-modal

Fenêtre au-dessus de la page, dans un `plbls-modal__fond`. Balise `<plbls-modal title>` pour l’ouverture et le focus.

**À préférer** : `Modal, confirmer()`

```html
<div class="plbls-modal">
  <div class="plbls-modal__entete"><h3>Titre</h3><button class="plbls-modal__fermer" type="button" aria-label="Fermer">✕</button></div>
  <div class="plbls-modal__corps">Le contenu de la fenêtre.</div>
</div>
```

### plbls-tooltip

Infobulle au survol : `data-plbls-tooltip` sur l’élément, le reste est posé par `@plbls/ui`. Dans Estompe, `title` suffit.

```html
<span class="plbls-tooltip" style="position: static">Aide</span>
```

## Classes v-*

### v-titre · v-eyebrow · v-lbl · v-note

Textes : titre, surtitre, libellé, note grise.

```html
<p class="v-eyebrow">Surtitre</p>
<p class="v-titre">Titre</p>
<p class="v-lbl">Libellé</p>
<p class="v-note">Une note, avec un <b>mot fort</b>.</p>
```

### v-mute · v-mute2 · v-mono · v-ell · v-sr · v-surl · v-kbd

Retouches de texte : gris, gris clair, chasse fixe, coupé sur une ligne, lu seulement par un lecteur d’écran, surligné, touche de clavier.

```html
<span class="v-mute">Gris</span>
<span class="v-mute2">Gris clair</span>
<span class="v-mono">12:30</span>
<span class="v-ell" style="max-width: 90px">Un texte trop long pour sa place</span>
<span class="v-surl">Surligné</span>
<span class="v-kbd">Échap</span>
<span class="v-sr">Lu seulement</span>
```

### v-card · v-well · v-hr

Cadre blanc, creux, trait.

```html
<div class="v-card">Cadre</div>
<div class="v-well">Creux</div>
<hr class="v-hr" style="width: 100%">
```

### v-actions

Rangée de boutons alignée à droite.

```html
<div class="v-actions" style="width: 100%">
  <button class="plbls-button plbls-button--contour" type="button">Annuler</button>
  <button class="plbls-button" type="button">Enregistrer</button>
</div>
```

### v-barre · v-barre-carte · v-barre-message · v-barre-boutons

Barre d’enregistrement collée en bas de page. `active` sur `v-barre-carte` : quelque chose attend.

**À préférer** : `BarreActions`

```html
<div style="width: 100%; overflow: clip"><div class="v-barre"><div class="v-barre-carte">
  <span class="v-barre-message">Aucune modification</span>
  <span class="v-barre-boutons"><button class="plbls-button" type="button" disabled>Enregistrer</button></span>
</div></div></div>
```

### v-barre-outils

Petite barre de boutons à icône.

```html
<div class="v-barre-outils">
  <button class="v-ib sm" type="button" aria-label="Gras"><b>G</b></button>
  <button class="v-ib sm" type="button" aria-label="Italique"><i>I</i></button>
</div>
```

### v-btn

Bouton du kit. Variantes `sec`, `ghost`, `rose`, `dgr` ; tailles `sm`, `lg`, `blk`.

**À préférer** : `Bouton`

```html
<button class="v-btn" type="button">Plein</button>
<button class="v-btn sec" type="button">Contour</button>
<button class="v-btn rose sm" type="button">Rose</button>
```

### v-rose

Rend rose un `plbls-button`.

**À préférer** : `Bouton variante="rose"`

```html
<button class="plbls-button v-rose" type="button">Rose</button>
```

### v-ib

Bouton carré à icône. États `on`, `solid`, `off`, `sq` ; tailles `sm`, `lg`.

**À préférer** : `BoutonIcone`

```html
<button class="v-ib" type="button" aria-label="Fermer">✕</button>
<button class="v-ib on" type="button" aria-label="Favori">★</button>
<button class="v-ib solid" type="button" aria-label="Ajouter">+</button>
```

### v-seg

Choix en segments.

**À préférer** : `Segments`

```html
<div class="v-seg"><button class="on" type="button">Semaine</button><button type="button">Mois</button></div>
```

### v-tabs

Onglets soulignés.

**À préférer** : `Segments apparence="onglets"`

```html
<div class="v-tabs"><button class="on" type="button">Films</button><button type="button">Séries</button></div>
```

### v-chip

Puce. État `on`, contour `line`.

**À préférer** : `Puce`

```html
<span class="v-chip">Texte</span>
<span class="v-chip on">Choisie</span>
<span class="v-chip line">Contour</span>
```

### v-tag

Étiquette. Tons `ok`, `att`, `dgr`, `info`, `rose`, `encre`.

**À préférer** : `Etiquette`

```html
<span class="v-tag">Neutre</span>
<span class="v-tag ok">Disponible</span>
<span class="v-tag dgr">Erreur</span>
```

### v-badge

Compteur rond. Variante `rose`.

```html
<span class="v-badge">3</span>
<span class="v-badge rose">12</span>
```

### v-alert

Message dans la page. Tons `ok`, `att`, `dgr`.

**À préférer** : `Alerte`

```html
<div class="v-alert att">Ton stockage est presque plein.</div>
```

### v-empty

Rien à afficher.

**À préférer** : `EtatVide`

```html
<div class="v-empty">Aucun film pour ces filtres.</div>
```

### v-toast

Message bref, sans position.

```html
<div class="v-toast">Lien copié</div>
```

### v-prog

Barre d’avancement. Variante `rose`.

**À préférer** : `Progression`

```html
<div class="v-prog" style="width: 100%"><i style="width: 40%"></i></div>
```

### v-sk

Forme grise pendant un chargement.

**À préférer** : `Squelette`

```html
<div class="v-sk" style="width: 160px; height: 16px"></div>
```

### v-wave

Barres de niveau d’un son.

```html
<div class="v-wave" aria-hidden="true"><i style="height: 8px"></i><i style="height: 20px"></i><i style="height: 14px"></i><i style="height: 24px"></i></div>
```

### v-menu · v-mi · v-mh · v-sep

Menu : entrées, titre de groupe, trait. États `on` et `dgr` d’une entrée.

**À préférer** : `menuFrom`

```html
<div class="v-menu">
  <div class="v-mh">Message</div>
  <button class="v-mi" type="button">Copier</button>
  <div class="v-sep"></div>
  <button class="v-mi dgr" type="button">Supprimer</button>
</div>
```

### v-av · v-pr · v-parle

Avatar, sa présence (`abs`, `dnd`, `off`) et l’anneau de celui qui parle. Tailles `s`, `m`, `l`, `xl` ; couleurs `c1` à `c6`. Dans Estompe : le composant `Avatar` de l’app.

```html
<span class="v-av c1" aria-hidden="true">A<span class="v-pr"></span></span>
<span class="v-av m c2" aria-hidden="true">B<span class="v-pr dnd"></span></span>
<span class="v-av m c3 v-parle" aria-hidden="true">C</span>
```

### v-dock

Barre sombre des commandes d’un appel.

```html
<div class="v-dock">Salon du soir<button class="v-ib" type="button" aria-label="Quitter">✕</button></div>
```

### v-anim-monte · v-anim-fondu · v-anim-trace · v-survol

Entrées animées (monte, apparaît, se trace), coupées si le système réduit les animations. `v-survol` : caché tant que la souris n’est pas sur le parent.

```html
<span class="v-anim-monte">Monte</span>
<span class="v-anim-fondu">Apparaît</span>
<span class="v-anim-trace">Se trace</span>
<span class="v-well">Survole-moi <span class="v-survol">✓</span></span>
```

### v-voile

Fond flouté derrière une fenêtre.

```html
<div class="v-voile" style="padding: 16px">Contenu derrière le voile</div>
```
