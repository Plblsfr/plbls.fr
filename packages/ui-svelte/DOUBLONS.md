# Doublons de l'interface

Ce qui, dans `web/estompe/src` et `apps/estompe/*/src`, refait encore à la main ce qu'un composant de la lib fait, ou ce qui se répète
d'écran en écran sans composant commun. Comptes relevés par recherche dans les fichiers `.svelte` et `.css` ; à tenir à jour quand une
migration avance (retirer la ligne quand le compte tombe à zéro).

## Déjà dans la lib, cas restants

Les cas simples sont migrés. Ceux qui restent ont une raison : contenu que le composant ne sait pas porter, style local qui vise le
bouton lui-même, ou rendu à vérifier à l'écran avant de changer.

| Motif écrit à la main | Restant | Remplacement | Ce qui bloque |
|---|---|---|---|
| `<button class="plbls-button">` | 57 | `Bouton` | directives `class:` (`class:is-busy` → `occupe`), boutons dont le `<style>` local vise `button`, boutons qui contiennent un autre bouton |
| `<button class="v-ib">` | 40 | `BoutonIcone` | contenu autre qu'une icône (pastille, compteur, avatar), directives `use:`/`class:`, classes visées par le style local (`.vn-dgr`, `.pc-menu`, `.lect-ib`…) |
| `v-tag` | 56 | `Etiquette` | ton calculé avec les codes du kit (`{queueTone(q.state)}` → `ok`, `att`, `dgr`) : passer ces fonctions aux tons d'`Etiquette` |
| `<input type="search">` dans un habillage propre | 21 | `ChampRecherche` | habillages à icône voisine (`.gifp-search`, `.members-filtre`, `.grf-recherche`, `.p-cherche`) à aligner sur le dessin commun ; combobox (`RechercheLieu`, ajout de détenteurs de `BadgeAdmin`) |
| `v-chip` | 21 | `Puce`, `Segments apparence="puces"` | choix multiples (`CreateChannelModal`), état `line` lié au choix (`ModerationModal`, `PollModal`) |
| `v-alert` / `plbls-alert` | 10 | `Alerte` | superposées à la vidéo (`lecteur-msg` de `FilmPlayer` et `WatchTogether`), alertes qui portent une barre de progression (replay Windows) |
| `v-seg` / `v-tabs` | 7 | `Segments` | libellés courts avec libellé accessible long (`SearchModal`), réactions emoji (`MessageItem`), segments d'icônes (`VideosView`), épaisseurs (`DrawPlay`) |
| `v-empty` | 4 | `EtatVide` (`action`) | `HomeView` (`.depart`), `ArrReleases` (chargeur dedans), `SillonNoAccess` (titre `h2`), `ReplayGalerie` |
| `.v-btn` | 32 | `Bouton` | dessin du kit v3 (40 px, `sec`, `ghost`) différent de `plbls-button` : choisir un des deux dessins |
| `plbls-badge` | 9 | `Etiquette` | dessin plus petit (20 px) |

## Pas encore de composant

| Motif | Copies | Composant à créer |
|---|---|---|
| En-tête de section avec bouton tiroir (burger), titre et actions | 14 | `EnteteSection` |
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
| Indicateur d'enregistrement au micro : point, chrono et barres de niveau (`VoiceNote`, `SoundboardSettings`) | 2 | `IndicateurEnregistrement` |

## Formateurs

`octets`, `duree` et `pluriel` sont dans la lib. Restent :

- `taille` des téléchargements d'Entracte (`sections/entracte/telechargements.ts`) : en Mo et Go seulement, 1 Mo au moins, voulu pour
  l'avancement d'un téléchargement ;
- les durées de temps passé (`duree` de Sablier, d'Escale, `dureeLisible`, `seedingTime` de Régie) : arrondis et unités propres à chaque usage ;
- `pluriel` de Sablier et de Tirelire, qui passent par leur `nombre` (arrondi, espace fine) ;
- une vingtaine de `toLocaleDateString` avec options recopiées.

## CSS

- Deux systèmes de jetons : ceux de `@plbls/ui` et ceux de `jetons.css`, réconciliés par une surcharge `html:root`. Les alias v2
  (`--creme`, `--noir`, `--rayon*`) sont encore lus par des écrans.
- 201 couleurs écrites en dur ; les valeurs du thème sombre sont recopiées à la main dans le lecteur et la visionneuse.
- Pas d'échelle typographique (`font-size` en pixels) ni d'échelle d'espacement (`gap` littéraux).
- `z-index` littéraux à côté de l'échelle `--z-*`.
- Points de rupture dispersés (560, 640, 720, 760, 900, 1100 px…).
- `.mono` (161 usages, taille héritée) et `.v-mono` (12 px) : deux dessins de chasse fixe, à ramener à un seul.
- `@keyframes` identiques sous plusieurs noms.
- 4 rangées d'actions alignées à droite écrites hors des modals, à passer à `.v-actions`.
