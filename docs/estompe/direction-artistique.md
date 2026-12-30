# Direction artistique d'Estompe : plbls-ui v3 « Calque »

Estompe garde ce qui fait plbls.fr (le papier, l'encre, le coup de surligneur) et organise l'interface en trois calques,
un Dock unique et une palette de commandes. Les styles sont posés au-dessus de plbls-ui, sans toucher à `web/socle/vendor/plbls-ui`.

## Feuilles de style

| Fichier | Contenu |
|---|---|
| `packages/ui-svelte/src/styles/jetons.css` | Jetons des thèmes « Papier » (`light`), « Sépia » (`sepia`), « Fusain » (`dark`), « Nuit » (`nuit`, violet, celui de Virage la nuit) et noir pur (`oled`) ; `auto` suit le système entre Papier et Fusain ; `jetons.test.ts` refuse un texte dont le contraste passe sous 4,5 ; échelle `--z-*` ; alias des anciens jetons v2 (`--creme`, `--noir`, `--rayon*`…) |
| `packages/ui-svelte/src/styles/kit.css` | Apparence v3 des composants `plbls-*`, utilitaires préfixés `v-` (`.v-btn`, `.v-ib`, `.v-tag`, `.v-chip`, `.v-menu`, `.v-av`, `.v-parle`…), menu contextuel et confirmation |
| `web/socle/styles/emoji.css` | Police couleur des emojis (`Estompe Emoji`) |
| `web/socle/styles/gabarit.css` | Grille (rail, panneau, contenu, marge), panneau de navigation, Dock, tiroir et barre d'onglets mobiles ; le rail, l'en-tête de page et les onglets des services dans le panneau ont leur style dans `ServerRail`, `EntetePage` (lib) et `ServiceNav` |
| `web/apps/estompe/styles/` (`messagerie.css`, `vocal.css`), `web/socle/styles/acces.css`, `web/plbls/src/styles/parametres.css` | Styles partagés de chaque zone ; le reste est dans le `<style>` des composants |

`web/socle/styles/app.css` ne garde que la base (z-index, `body`, focus, barres de défilement, présence) et quelques classes communes.

## Principes

1. **Trois calques** : navigation, contenu, et une marge à onglets (Membres, Épinglés) masquable par Ctrl+. ; sa largeur est mémorisée.
   La navigation est un rail d'encre étiqueté (services, puis serveurs), déplié au départ, à côté du panneau de ce qui est ouvert. Le choix replié ou déplié est mémorisé ; le bouton du rail l'anime (le rail s'élargit ou se resserre, le contenu glisse avec lui). Deux autres présentations se choisissent dans les paramètres sur ordinateur : l'arbre, une seule colonne sans panneau (services en tuiles, pages du service ouvert, salons dépliés sous leur serveur, comme le tiroir du téléphone ; replié, il ne garde que les icônes), et une barre d'espaces en haut avec les services en onglets.
2. **Le rose surligne** l'actif, une mention, une sélection, la voix qui parle ; `--rose-fonce` pour les aplats et traits, `--rose-texte` dès qu'il y a du texte, `--rose-doux` pour le survol.
   Les états (`--ok`, `--attention`, `--danger`, `--info`) ont un fond et une encre, toujours doublés d'une icône.
3. **Un seul Dock** d'encre en bas du panneau, ou du menu en arbre et sur téléphone (là, sans ma carte, reprise par l'onglet « Moi ») : vocal, musique partagée, écoute personnelle, mise à jour, puis ma carte ; rail replié, il se réduit à ma carte, aux réglages et aux boutons du vocal.
4. **Tout passe par Ctrl K** : la palette va à un serveur, un salon, un MP ou un espace, lance une action existante, ou cherche dans les messages avec les filtres.
5. **Lisible sans couleur** : présence par formes (disque, demi-lune, barre, anneau), contraste AA dans tous les thèmes, cibles de 44 px au toucher, focus visible.
6. **Un code, quatre écrans** : sous 1200 px la marge passe par-dessus le contenu, sous 900 px la navigation devient un tiroir unique (services en grille, salons dépliés sous leur serveur) avec barre d'onglets et la marge une feuille.
   Rail et panneau prennent jusqu'à 450 px : une page qui change de disposition regarde la largeur de son volet (`@container`), pas celle de la fenêtre (`@media`).
7. **Rien en double** : chercher dans les composants, adapter celui qui s'en approche, ne créer qu'ensuite ; un élément fait deux fois devient un composant ([« Avant de créer »](../../packages/ui-svelte/README.md#avant-de-créer)).

## Typographie, formes, mouvement

- Bricolage Grotesque (titres), Instrument Sans (texte, 15 px), JetBrains Mono (heures, compteurs, codes, raccourcis) : polices auto-hébergées (`@fontsource-variable`).
- Aucun texte sous 12 px (`--t-min` dans `jetons.css`), aucune phrase sous 14 px (`.v-note`, `.plbls-field__aide`) ; `scripts/check-tailles.mjs`, lancé par `npm run lint`, refuse une taille plus petite.
- Guillemets « » : taper une espace ordinaire, `web/plbls/vite.config.ts` la rend insécable à la construction.
- La couleur d'un rôle passe par `couleurLisible` (`lib/roles.ts`) avant d'écrire un nom : la teinte reste, la clarté suit le thème (`--nom-min`, `--nom-max`).
- Rayons 6, 10, 14, 20, 28 et pilule ; avatars et pavés en carrés adoucis. Élévations `--o1` (posé), `--o2` (menu), `--o3` (fenêtre).
- Icônes : `Icon` de `@plbls/ui-svelte`, trait de 1,8 sur une grille de 24, noms français (`epingle`, `repondre`, `micoff`…) ; les anciens noms restent acceptés.
- Mouvement : `--d` (160 ms), `--d-l` (280 ms), `--sortie`, `--ressort` ; uniquement `transform` et `opacity`. Les animations sont coupées par
  `prefers-reduced-motion` ou par le réglage « Réduire les animations » (Apparence, `data-motion="reduit"` sur la racine).
- Gestes : la ligne « nouveaux messages » se trace, la voix qui parle respire (contour rose), le dernier message reçu monte de 6 px.

## Densité

Confortable : messages à 15 px, avatar 36 px. Compacte (`data-density`) : 14 px, avatar masqué, heure et pseudo sur la même ligne.
