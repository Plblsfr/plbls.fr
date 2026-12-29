import type { Fiche } from './fiches'

type Classe = Pick<Fiche, 'nom' | 'resume' | 'exemple' | 'preferer'>

const PLBLS: Classe[] = [
  { nom: 'plbls-button', preferer: 'Bouton', resume: 'Bouton texte. Variantes `--contour`, `--discret`, `--lien`, `v-rose` ; modificateurs `--compact`, `--block`, `--danger`, `is-busy`.', exemple: `<button class="plbls-button" type="button">Plein</button>
<button class="plbls-button plbls-button--contour" type="button">Contour</button>
<button class="plbls-button plbls-button--discret plbls-button--compact" type="button">Discret</button>` },
  { nom: 'plbls-field · plbls-input · plbls-textarea · plbls-select', resume: 'Champ de formulaire : libellé, saisie, aide ou erreur. États `--error` et `aria-invalid="true"`.', exemple: `<div class="plbls-field">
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
</div>` },
  { nom: 'plbls-checkbox', resume: 'Case à cocher avec son libellé. Une case native sans classe prend déjà le même dessin.', exemple: `<label class="plbls-checkbox">
  <input class="plbls-checkbox__input" type="checkbox" checked>
  <span class="plbls-checkbox__case" aria-hidden="true"></span>
  <span class="plbls-checkbox__texte">Recevoir les nouveautés</span>
</label>` },
  { nom: 'plbls-toggle', preferer: 'Interrupteur', resume: 'Interrupteur avec son libellé.', exemple: `<label class="plbls-toggle">
  <input class="plbls-toggle__input" type="checkbox" role="switch" checked>
  <span class="plbls-toggle__piste" aria-hidden="true"></span>
  <span class="plbls-toggle__texte">Notifications</span>
</label>` },
  { nom: 'plbls-chip', preferer: 'Puce', resume: 'Filtre arrondi. État actif par `is-active` ou `aria-pressed="true"`.', exemple: `<button class="plbls-chip" type="button" aria-pressed="true">Photos</button>
<button class="plbls-chip" type="button" aria-pressed="false">Vidéos</button>` },
  { nom: 'plbls-tabs', preferer: 'Segments', resume: 'Onglets en segments.', exemple: `<div class="plbls-tabs" role="tablist" aria-label="Compte">
  <button class="plbls-tabs__onglet" type="button" role="tab" aria-selected="true">Profil</button>
  <button class="plbls-tabs__onglet" type="button" role="tab" aria-selected="false">Sécurité</button>
</div>` },
  { nom: 'plbls-otp', resume: 'Code à usage unique, une case par chiffre. Balise `<plbls-otp-input length="6">` pour la saisie ; `--error` après un code faux.', exemple: `<div class="plbls-otp">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 1" value="4">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 2" value="2">
  <input class="plbls-otp__case" maxlength="1" inputmode="numeric" aria-label="Chiffre 3">
</div>` },
  { nom: 'plbls-copy-field', resume: 'Valeur en lecture seule à copier. Balise `<plbls-copy-field label value>` pour la copie.', exemple: `<div class="plbls-copy-field" style="width: 100%">
  <span class="plbls-copy-field__label">Lien d’invitation</span>
  <div class="plbls-copy-field__ligne">
    <input class="plbls-copy-field__valeur" readonly aria-label="Lien d’invitation" value="https://exemple.fr/i/exemple">
    <button class="plbls-copy-field__copier" type="button">Copier</button>
  </div>
</div>` },
  { nom: 'plbls-dropzone', preferer: 'BoutonFichier pour un simple bouton', resume: 'Zone où déposer des fichiers. Balise `<plbls-dropzone accept multiple>` pour le dépôt ; `is-over` au survol.', exemple: `<label class="plbls-dropzone">
  <input type="file" class="plbls-dropzone__entree">
  <span class="plbls-dropzone__icone" aria-hidden="true">↑</span>
  <span class="plbls-dropzone__texte">Dépose un fichier ou touche pour choisir</span>
</label>` },
  { nom: 'plbls-strength', resume: 'Solidité d’un mot de passe. Balise `<plbls-password-strength value>` pour le calcul.', exemple: `<div class="plbls-strength" style="width: 100%">
  <div class="plbls-strength__barres" role="progressbar" aria-label="Solidité" aria-valuemin="0" aria-valuemax="4" aria-valuenow="2">
    <span class="plbls-strength__barre is-filled"></span><span class="plbls-strength__barre is-filled"></span>
    <span class="plbls-strength__barre"></span><span class="plbls-strength__barre"></span>
  </div>
  <span class="plbls-strength__libelle">Moyen</span>
</div>` },
  { nom: 'plbls-navbar', preferer: 'EntetePage dans l’app', resume: 'Barre du haut d’un site : marque et liens.', exemple: `<header class="plbls-navbar">
  <span class="plbls-navbar__marque">plbls</span>
  <nav class="plbls-navbar__liens" aria-label="Exemple de navigation">
    <a class="plbls-navbar__lien is-active" aria-current="page">Accueil</a>
    <a class="plbls-navbar__lien">Projets</a>
  </nav>
</header>` },
  { nom: 'plbls-sidebar', resume: 'Navigation en colonne, repliée sur téléphone.', exemple: `<div class="plbls-sidebar is-open">
  <aside class="plbls-sidebar__colonne" style="position: static; height: auto">
    <nav class="plbls-sidebar__liens" aria-label="Exemple de colonne">
      <a class="plbls-sidebar__lien is-active"><span>Pour moi</span><span class="plbls-sidebar__compte">3</span></a>
      <a class="plbls-sidebar__lien"><span>Archives</span></a>
    </nav>
  </aside>
</div>` },
  { nom: 'plbls-dropdown', preferer: 'menuFrom', resume: 'Menu déroulant. Balise `<plbls-dropdown-menu>` pour l’ouverture.', exemple: `<div class="plbls-dropdown">
  <div class="plbls-dropdown__menu" role="menu" aria-label="Exemple de menu" style="position: static">
    <button class="plbls-dropdown__item" type="button" role="menuitem">Renommer</button>
    <button class="plbls-dropdown__item plbls-dropdown__item--danger" type="button" role="menuitem">Supprimer</button>
  </div>
</div>` },
  { nom: 'plbls-pagination', resume: 'Page précédente et suivante. Balise `<plbls-pagination page total>`.', exemple: `<nav class="plbls-pagination" aria-label="Exemple de pagination">
  <button class="plbls-pagination__fleche" type="button" aria-label="Page précédente">←</button>
  <span class="plbls-pagination__etat">2 / 9</span>
  <button class="plbls-pagination__fleche" type="button" aria-label="Page suivante">→</button>
</nav>` },
  { nom: 'plbls-alert', preferer: 'Alerte', resume: 'Message dans la page. Tons `--succes` et `--erreur`.', exemple: `<div class="plbls-alert plbls-alert--succes">
  <p class="plbls-alert__titre">Enregistré</p>
  <div class="plbls-alert__corps">Tes réglages sont à jour.</div>
</div>` },
  { nom: 'plbls-toast · plbls-toast-pile', resume: 'Message bref en bas de l’écran, empilé dans `plbls-toast-pile`. Balise `<plbls-toast-container>` et `toast`.', exemple: `<div class="plbls-toast-pile" style="position: static">
  <div class="plbls-toast plbls-toast--succes">
    <span>Message supprimé</span>
    <button class="plbls-toast__action" type="button">Annuler</button>
  </div>
</div>` },
  { nom: 'plbls-spinner', preferer: 'Loader', resume: 'Rond de chargement. Taille `--sm`.', exemple: `<span class="plbls-spinner" role="img" aria-label="Chargement"></span>
<span class="plbls-spinner plbls-spinner--sm" role="img" aria-label="Chargement"></span>` },
  { nom: 'plbls-progress', preferer: 'Progression', resume: 'Barre d’avancement avec son en-tête.', exemple: `<div class="plbls-progress">
  <div class="plbls-progress__entete"><span>Envoi</span><span>40 %</span></div>
  <div class="plbls-progress__piste" role="progressbar" aria-label="Envoi" aria-valuenow="40" aria-valuemin="0" aria-valuemax="100">
    <div class="plbls-progress__remplissage" style="width: 40%"></div>
  </div>
</div>` },
  { nom: 'plbls-empty-state', preferer: 'EtatVide', resume: 'Rien à afficher : titre, phrase, action.', exemple: `<div class="plbls-empty-state"><h3>Aucune photo</h3><p>Ajoute la première.</p></div>` },
  { nom: 'plbls-badge', preferer: 'Etiquette', resume: 'Petite étiquette. Variantes `--ami` et `--famille`.', exemple: `<span class="plbls-badge">Moi</span>
<span class="plbls-badge plbls-badge--ami">Ami</span>
<span class="plbls-badge plbls-badge--famille">Famille</span>` },
  { nom: 'plbls-status', preferer: 'Etiquette', resume: 'État d’un élément. Tons `--accent`, `--positif`, `--negatif`.', exemple: `<span class="plbls-status">Brouillon</span>
<span class="plbls-status plbls-status--accent">En ligne</span>
<span class="plbls-status plbls-status--positif">Payé</span>
<span class="plbls-status plbls-status--negatif">En retard</span>` },
  { nom: 'plbls-avatar', resume: 'Photo ou initiales. Tailles `--sm` et `--lg`. Dans Estompe : le composant `Avatar` de l’app.', exemple: `<span class="plbls-avatar plbls-avatar--sm" role="img" aria-label="Alice">A</span>
<span class="plbls-avatar" role="img" aria-label="Bastien">B</span>
<span class="plbls-avatar plbls-avatar--lg" role="img" aria-label="Chloé">C</span>` },
  { nom: 'plbls-card', preferer: 'v-card pour un simple cadre', resume: 'Carte cliquable : étiquette, nom, description.', exemple: `<div class="plbls-card">
  <span class="plbls-badge">Projet</span>
  <h3 class="plbls-card__nom">Album de famille</h3>
  <p class="plbls-card__description">Les photos de l’été, triées par jour.</p>
</div>` },
  { nom: 'plbls-panel', resume: 'Grand cadre avec un titre.', exemple: `<section class="plbls-panel" aria-label="Exemple de panneau">
  <h3 class="plbls-panel__titre">Profil</h3>
  <p>Le contenu du panneau.</p>
</section>` },
  { nom: 'plbls-stat-tile', resume: 'Chiffre et son libellé.', exemple: `<div class="plbls-stat-tile"><span class="plbls-stat-tile__valeur">42</span><span class="plbls-stat-tile__label">photos</span></div>` },
  { nom: 'plbls-file-row', resume: 'Ligne d’un fichier joint : nom, taille, suppression.', exemple: `<div class="plbls-file-row">
  <div class="plbls-file-row__details">
    <span class="plbls-file-row__nom">rapport.pdf</span>
    <span class="plbls-file-row__taille">1,2 Mo</span>
  </div>
  <button class="plbls-file-row__supprimer" type="button" aria-label="Supprimer rapport.pdf">✕</button>
</div>` },
  { nom: 'plbls-table', resume: 'Tableau. Balise `<plbls-data-table>` pour le tri ; `--cliquable` pour des lignes à ouvrir.', exemple: `<table class="plbls-table">
  <thead><tr><th scope="col">Nom</th><th scope="col">Taille</th></tr></thead>
  <tbody><tr><td>rapport.pdf</td><td>1,2 Mo</td></tr><tr><td>photo.jpg</td><td>3 Mo</td></tr></tbody>
</table>` },
  { nom: 'plbls-tag-stack', resume: 'Liste d’étiquettes à la suite.', exemple: `<ul class="plbls-tag-stack"><li>Rust</li><li>Svelte</li></ul>` },
  { nom: 'plbls-project-row', resume: 'Ligne d’un projet : nom, description, outils, statut.', exemple: `<div class="plbls-project-row" style="margin: 0">
  <div class="plbls-project-row__entete"><span class="plbls-project-row__nom">Plbls</span><span class="plbls-badge">Moi</span></div>
  <p class="plbls-project-row__description">Messagerie et services pour la famille.</p>
  <div class="plbls-project-row__stack">Rust <span class="plbls-project-row__sep">—</span> Svelte</div>
  <span class="plbls-project-row__statut">en cours</span>
</div>` },
  { nom: 'plbls-hero', resume: 'Grand titre d’une page d’accueil de site.', exemple: `<section class="plbls-hero" aria-label="Exemple d’accueil" style="padding: 0"><h3 class="plbls-hero__titre">On bricole ici</h3><p class="plbls-hero__sous">Des services pour les amis.</p></section>` },
  { nom: 'plbls-section-header', resume: 'Titre et introduction d’une partie de page.', exemple: `<header class="plbls-section-header" style="padding: 0"><h2>Projets</h2><p class="plbls-section-header__intro">Ce qui tourne en ce moment.</p></header>` },
  { nom: 'plbls-highlight', preferer: 'v-surl dans l’app', resume: 'Mot surligné de rose.', exemple: `<p>Ici, on <span class="plbls-highlight">bricole</span>.</p>` },
  { nom: 'plbls-footer', resume: 'Pied de page d’un site.', exemple: `<footer class="plbls-footer" style="margin: 0; padding: 16px 0"><p>plbls <span class="plbls-footer__version">v2</span></p></footer>` },
  { nom: 'plbls-modal', preferer: 'Modal, confirmer()', resume: 'Fenêtre au-dessus de la page, dans un `plbls-modal__fond`. Balise `<plbls-modal title>` pour l’ouverture et le focus.', exemple: `<div class="plbls-modal">
  <div class="plbls-modal__entete"><h3>Titre</h3><button class="plbls-modal__fermer" type="button" aria-label="Fermer">✕</button></div>
  <div class="plbls-modal__corps">Le contenu de la fenêtre.</div>
</div>` },
  { nom: 'plbls-tooltip', resume: 'Infobulle au survol : `data-plbls-tooltip` sur l’élément, le reste est posé par `@plbls/ui`. Dans Estompe, `title` suffit.', exemple: `<span class="plbls-tooltip" style="position: static">Aide</span>` },
]

const KIT: Classe[] = [
  { nom: 'v-titre · v-eyebrow · v-lbl · v-note', resume: 'Textes : titre, surtitre, libellé, note grise.', exemple: `<p class="v-eyebrow">Surtitre</p>
<p class="v-titre">Titre</p>
<p class="v-lbl">Libellé</p>
<p class="v-note">Une note, avec un <b>mot fort</b>.</p>` },
  { nom: 'v-mute · v-mute2 · v-mono · v-ell · v-sr · v-surl · v-kbd', resume: 'Retouches de texte : gris, gris clair, chasse fixe, coupé sur une ligne, lu seulement par un lecteur d’écran, surligné, touche de clavier.', exemple: `<span class="v-mute">Gris</span>
<span class="v-mute2">Gris clair</span>
<span class="v-mono">12:30</span>
<span class="v-ell" style="max-width: 90px">Un texte trop long pour sa place</span>
<span class="v-surl">Surligné</span>
<span class="v-kbd">Échap</span>
<span class="v-sr">Lu seulement</span>` },
  { nom: 'v-card · v-well · v-hr', resume: 'Cadre blanc, creux, trait.', exemple: `<div class="v-card">Cadre</div>
<div class="v-well">Creux</div>
<hr class="v-hr" style="width: 100%">` },
  { nom: 'v-actions', resume: 'Rangée de boutons alignée à droite.', exemple: `<div class="v-actions" style="width: 100%">
  <button class="plbls-button plbls-button--contour" type="button">Annuler</button>
  <button class="plbls-button" type="button">Enregistrer</button>
</div>` },
  { nom: 'v-barre · v-barre-carte · v-barre-message · v-barre-boutons', preferer: 'BarreActions', resume: 'Barre d’enregistrement collée en bas de page. `active` sur `v-barre-carte` : quelque chose attend.', exemple: `<div style="width: 100%; overflow: clip"><div class="v-barre"><div class="v-barre-carte">
  <span class="v-barre-message">Aucune modification</span>
  <span class="v-barre-boutons"><button class="plbls-button" type="button" disabled>Enregistrer</button></span>
</div></div></div>` },
  { nom: 'v-barre-outils', resume: 'Petite barre de boutons à icône.', exemple: `<div class="v-barre-outils">
  <button class="v-ib sm" type="button" aria-label="Gras"><b>G</b></button>
  <button class="v-ib sm" type="button" aria-label="Italique"><i>I</i></button>
</div>` },
  { nom: 'v-btn', preferer: 'Bouton', resume: 'Bouton du kit. Variantes `sec`, `ghost`, `rose`, `dgr` ; tailles `sm`, `lg`, `blk`.', exemple: `<button class="v-btn" type="button">Plein</button>
<button class="v-btn sec" type="button">Contour</button>
<button class="v-btn rose sm" type="button">Rose</button>` },
  { nom: 'v-rose', preferer: 'Bouton variante="rose"', resume: 'Rend rose un `plbls-button`.', exemple: `<button class="plbls-button v-rose" type="button">Rose</button>` },
  { nom: 'v-ib', preferer: 'BoutonIcone', resume: 'Bouton carré à icône. États `on`, `solid`, `off`, `sq` ; tailles `sm`, `lg`.', exemple: `<button class="v-ib" type="button" aria-label="Fermer">✕</button>
<button class="v-ib on" type="button" aria-label="Favori">★</button>
<button class="v-ib solid" type="button" aria-label="Ajouter">+</button>` },
  { nom: 'v-seg', preferer: 'Segments', resume: 'Choix en segments.', exemple: `<div class="v-seg"><button class="on" type="button">Semaine</button><button type="button">Mois</button></div>` },
  { nom: 'v-tabs', preferer: 'Segments apparence="onglets"', resume: 'Onglets soulignés.', exemple: `<div class="v-tabs"><button class="on" type="button">Films</button><button type="button">Séries</button></div>` },
  { nom: 'v-chip', preferer: 'Puce', resume: 'Puce. État `on`, contour `line`.', exemple: `<span class="v-chip">Texte</span>
<span class="v-chip on">Choisie</span>
<span class="v-chip line">Contour</span>` },
  { nom: 'v-tag', preferer: 'Etiquette', resume: 'Étiquette. Tons `ok`, `att`, `dgr`, `info`, `rose`, `encre`.', exemple: `<span class="v-tag">Neutre</span>
<span class="v-tag ok">Disponible</span>
<span class="v-tag dgr">Erreur</span>` },
  { nom: 'v-badge', resume: 'Compteur rond. Variante `rose`.', exemple: `<span class="v-badge">3</span>
<span class="v-badge rose">12</span>` },
  { nom: 'v-alert', preferer: 'Alerte', resume: 'Message dans la page. Tons `ok`, `att`, `dgr`.', exemple: `<div class="v-alert att">Ton stockage est presque plein.</div>` },
  { nom: 'v-empty', preferer: 'EtatVide', resume: 'Rien à afficher.', exemple: `<div class="v-empty">Aucun film pour ces filtres.</div>` },
  { nom: 'v-toast', resume: 'Message bref, sans position.', exemple: `<div class="v-toast">Lien copié</div>` },
  { nom: 'v-prog', preferer: 'Progression', resume: 'Barre d’avancement. Variante `rose`.', exemple: `<div class="v-prog" style="width: 100%"><i style="width: 40%"></i></div>` },
  { nom: 'v-sk', preferer: 'Squelette', resume: 'Forme grise pendant un chargement.', exemple: `<div class="v-sk" style="width: 160px; height: 16px"></div>` },
  { nom: 'v-wave', resume: 'Barres de niveau d’un son.', exemple: `<div class="v-wave" aria-hidden="true"><i style="height: 8px"></i><i style="height: 20px"></i><i style="height: 14px"></i><i style="height: 24px"></i></div>` },
  { nom: 'v-menu · v-mi · v-mh · v-sep', preferer: 'menuFrom', resume: 'Menu : entrées, titre de groupe, trait. États `on` et `dgr` d’une entrée.', exemple: `<div class="v-menu">
  <div class="v-mh">Message</div>
  <button class="v-mi" type="button">Copier</button>
  <div class="v-sep"></div>
  <button class="v-mi dgr" type="button">Supprimer</button>
</div>` },
  { nom: 'v-av · v-pr · v-parle', resume: 'Avatar, sa présence (`abs`, `dnd`, `off`) et l’anneau de celui qui parle. Tailles `s`, `m`, `l`, `xl` ; couleurs `c1` à `c6`. Dans Estompe : le composant `Avatar` de l’app.', exemple: `<span class="v-av c1" aria-hidden="true">A<span class="v-pr"></span></span>
<span class="v-av m c2" aria-hidden="true">B<span class="v-pr dnd"></span></span>
<span class="v-av m c3 v-parle" aria-hidden="true">C</span>` },
  { nom: 'v-dock', resume: 'Barre sombre des commandes d’un appel.', exemple: `<div class="v-dock">Salon du soir<button class="v-ib" type="button" aria-label="Quitter">✕</button></div>` },
  { nom: 'v-anim-monte · v-anim-fondu · v-anim-trace · v-survol', resume: 'Entrées animées (monte, apparaît, se trace), coupées si le système réduit les animations. `v-survol` : caché tant que la souris n’est pas sur le parent.', exemple: `<span class="v-anim-monte">Monte</span>
<span class="v-anim-fondu">Apparaît</span>
<span class="v-anim-trace">Se trace</span>
<span class="v-well">Survole-moi <span class="v-survol">✓</span></span>` },
  { nom: 'v-voile', resume: 'Fond flouté derrière une fenêtre.', exemple: `<div class="v-voile" style="padding: 16px">Contenu derrière le voile</div>` },
]

const fiche = (famille: Fiche['famille']) => (c: Classe): Fiche => ({ ...c, famille, props: [], html: true })

export const CLASSES: Fiche[] = [...PLBLS.map(fiche('Classes plbls-*')), ...KIT.map(fiche('Classes v-*'))]
