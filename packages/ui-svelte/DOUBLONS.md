# Doublons de l'interface

Ce qui, dans `web/estompe/src` et `apps/estompe/*/src`, refait encore à la main ce qu'un composant de la lib fait, ou ce qui se répète
d'écran en écran sans composant commun. Comptes relevés par recherche dans les fichiers `.svelte` et `.css` ; à tenir à jour quand une
migration avance (retirer la ligne quand le compte tombe à zéro).

## Déjà dans la lib, migration à finir

| Motif écrit à la main | Restant | Remplacement | Notes |
|---|---|---|---|
| `<div class="v-seg">` / `v-tabs` avec boutons `aria-pressed` ou `role="tab"` | 28 | `Segments` | restent surtout les segments à libellé riche (icône et texte court, emoji, compteur calculé dans le texte) et ceux qui gèrent leur clavier (`AccesAdmin`, `Marge`) |
| `v-alert` / `plbls-alert` à contenu riche (titre, bouton, lien, plusieurs paragraphes) | 38 | `Alerte` (`titre`, `action`) | les alertes d'une ligne sont migrées ; `WatchTogether` et `FilmPlayer` gardent `lecteur-msg` (superposées à la vidéo) |
| Bouton icône `ib`, `v-ib` et 7 autres classes (`ms-btn`, `ctl`, `ed-ib`…) | ~150 | `BoutonIcone` | libellé et raccourci dans `title` à harmoniser au passage |
| `<input type="search">` avec icône et bouton d'effacement, anti-rebond refait par écran (9 versions) | 33 | `ChampRecherche` (`delai`, `onrecherche`) | `.film-search` (11 usages) est le modèle du composant |
| `<button class="plbls-button …">` | ~450 | `Bouton` | migration au fil des écrans touchés ; `plbls-button--secondaire` (`components/acces/Groupes.svelte`) n'existe pas dans le kit |
| `v-chip` cliquable ou retirable | 25 | `Puce` | |
| `v-tag` | 88 | `Etiquette` | |
| `v-prog` | 2 | `Progression` | `UpdateNotice` et `TelechargementsEnCours` (barre décorative, `aria-hidden`, état indéterminé) : ajouter `indetermine` à `Progression` avant |
| `v-empty` à contenu riche | 4 | `EtatVide` (`action`) | `HomeView` (`.depart`), `ArrReleases` (chargeur dedans), `SillonNoAccess` (titre `h2`), `ReplayGalerie` |
| Rangée de boutons en pied de modal (`.xx-f { display: flex; justify-content: flex-end; gap: 8px }`) | 9 | `Modal` (snippet `pied`) | |
| Piège de tabulation de `ProfileModal` | 1 | `bouclerTab` | filtre sur `offsetParent` (éléments affichés) au lieu de `[hidden]` : à aligner avant |

## Pas encore de composant

| Motif | Copies | Composant à créer |
|---|---|---|
| En-tête de section avec bouton tiroir (burger), titre et actions | 14 | `EnteteSection` |
| Navigation de section (onglets en liens d'une section de service) | 5 | `Segments mode="liens"` suffit, à appliquer |
| Chargement d'affiche ou de pochette en blob avec repli (`FilmPoster`, `EntractePoster`, `SillonCover`) | 3 | `Affiche` |
| Ligne de liste (vignette, titre, sous-titre, actions) | 4 versions | `LigneListe` |
| Tuile de statistique (valeur, libellé, variation) | 5 | `TuileStat` |
| Tableaux (6 styles de `table`) | 6 | classe `v-table` dans `kit.css`, puis `Tableau` |
| Mini-lecteurs (`MusicMini`, `SoloMini`, `SillonMini`) | 3 | `MiniLecteur` (présentation seule, l'état reste dans l'app) |
| Choix d'une conversation où envoyer (`FilmBadgeEnvoi`, `VoyageEnvoi`) | 2 | composant d'app commun (lit le store : reste dans `web/estompe`) |
| Sélecteurs à grille et recherche (`EmojiPicker`, `GifPicker`) | 2 | `GrilleChoix` |
| Coquille de réglages, menu latéral et panneau (`SettingsModal`, `ServerSettingsModal`) | 2 | `PanneauReglages` |
| Tiroir de navigation et fond (`scrim`) sur mobile | 3 vues | `Tiroir` |
| Carte d'annonce (`UpdateNotice`, `NouveautesNotice`) | 2 | `Annonce` |
| Jauge de stockage (`LimitesAdmin`, `AdminSpace`) | 2 | composant d'app sur `Progression` |

## Formateurs refaits

À regrouper dans un module `format` (lib si générique, sinon `web/estompe/src/lib`) : octets (6 copies), durées (9), temps relatif (4),
dates locales (~20 `toLocaleDateString` avec options recopiées), `pluriel`, nombres, euros.

## CSS

- Deux systèmes de jetons : ceux de `@plbls/ui` et ceux de `jetons.css`, réconciliés par une surcharge `html:root`. Les alias v2
  (`--creme`, `--noir`, `--rayon*`) sont encore lus par des écrans.
- 255 couleurs écrites en dur (62 dans `vocal.css`) ; les valeurs du thème sombre sont recopiées à la main dans le lecteur et la visionneuse.
- Pas d'échelle typographique : 614 `font-size` en pixels. Pas d'échelle d'espacement : 893 `gap` littéraux.
- `z-index` littéraux à côté de l'échelle `--z-*`.
- Points de rupture dispersés (560, 640, 720, 760, 900, 1100 px…).
- Classes en double : `ib`/`v-ib`, `v-btn`/`plbls-button`, `plbls-badge`/`v-tag`, `plbls-chip`/`v-chip`, `.mono`/`v-mono`,
  `.truncate`/`v-ell`, `.muted`/`v-mute`, `v-sr`/`plbls-sr-only` ; `@keyframes` identiques sous plusieurs noms.
