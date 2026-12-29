# Estompe — frontend

Svelte 5 + Vite + TypeScript, un seul code pour le web, la PWA (mobile) et l'app Windows, Android et iOS (Tauri 2). Thème
`@plbls/ui` embarqué dans `src/vendor/plbls-ui/` : copie générée depuis `packages/ui` par `npm run ui:sync` à la racine du dépôt (voir son README), polices auto-hébergées (`@fontsource-variable`).

## Développement

```sh
nvm use                                      # Node 26, lu dans le .nvmrc de la racine du dépôt
cp .env.example .env                         # VITE_API_URL, VITE_GATEWAY_URL
npm ci --prefix ../..                        # workspace npm : un seul package-lock.json, à la racine du dépôt
npm run dev          # http://localhost:5173
npm run check        # svelte-check (TypeScript 6 : svelte-check n'est pas encore compatible avec TypeScript 7)
npm test             # tests unitaires (vitest) : markdown/XSS, API, WebSocket, store, jetons PKCE…
npm run build
npm run e2e          # bout en bout : vrai navigateur + vrai backend (Rust requis, Docker ou variables E2E_)
npm run e2e:entracte # sections selon les permissions (Entracte seul, Estompe seul, les deux) : API simulées, sans Docker
npm run e2e:cinema   # mode cinéma du salon cinéma sur un écran de téléphone (portrait et paysage) : API simulées, serveur de dev
npm run e2e:defilement # défilement rapide d'une longue conversation (historique, liste fenêtrée, avec et sans ancrage du navigateur) : API simulée, serveur de dev
npm run e2e:sablier  # section Stats : permissions, périodes, récap, pastille, partage et profil, export, effacement, administration, Sablier arrêté : API simulées
npm run e2e:tirelire # section Tirelire : permission, import, liaison bancaire, accueil, questions, détail d'une catégorie, évolution, abonnements, périodes, écran de téléphone, axe, Tirelire arrêté : API simulées
npm run e2e:pellicule # section Pellicule : permission, planche par jour, visionneuse, favoris, archive, albums et partage, corbeille, import par morceaux : API simulée
npm run e2e:pellicule-solo # Pellicule seule : connexion, session expirée, accès refusé, panne, thème, installation, menu du téléphone : API simulée
```

`npm run e2e` compile le backend, lance PostgreSQL et LiveKit, un faux auth-gateway qui sert aussi de faux aegis
(`e2e/fake-gateway.mjs` : `PUT /v1/manifest` accepté, `POST /v1/effective` accorde tout le catalogue d'Estompe, sauf à `mallory`,
qui est refusé) et deux utilisateurs dans deux navigateurs (Chromium via Playwright : `npx playwright install chromium`, puis les bibliothèques
système de Chromium doivent être présentes).

## Structure

- `src/lib` : `api` (REST), `realtime` (WebSocket : ticket, reconnexion, ping, renouvellement de session, bandeau de coupure différé), `store.svelte.ts` (état et évènements),
  `markdown` (rendu + DOMPurify), `route.svelte.ts` (routeur sur le hash), `voice.svelte.ts` (LiveKit, chargé à la demande),
  `config.ts` (config d'exécution).
- `src/socle` : le socle, ce que tout service peut utiliser sans connaître les autres. Un service utilise le socle, jamais l'inverse, et jamais un autre service.
  - `registre.ts` : chaque service détaché s'y inscrit (`ServiceInscrit` : nom, icône, adresse, droit, onglets, recherche, reprise sur l'accueil, partages, réception de photos). Le menu, la recherche, l'accueil et le store lisent le registre.
  - `messagerie.ts` : point d'échange avec la messagerie (nom et photo d'une personne, choix d'un destinataire, envoi), fourni par `src/messagerie.ts`. Sans messagerie, un partage se fait par adresse e-mail.
  - `http.ts` (appels aux API) et `carte/` (fond IGN et géographie). Les autres fichiers du socle sont encore dans `lib` et `components` : liste `SOCLE` de `regles.test.ts`.
  - `src/services.ts` est le seul fichier qui nomme les services détachés. `regles.test.ts` fait échouer la CI si la règle est cassée.
  - Détacher un service : écrire `sections/<service>/service.ts`, l'inscrire dans `src/services.ts`, retirer son nom des fichiers communs, puis le passer de `A_DETACHER` à `DETACHES` dans `regles.test.ts`. Fait : Pellicule. Un nouveau service naît détaché.
  - `solo/` : cadre d'un service ouvert seul (connexion, demande d'accès, menu, thème, installation). L'entrée du service est dans `solo/<service>/` à la racine du frontend (page, icônes, `main.ts` qui appelle `demarrerSolo`), sans messagerie ni autre service. `npm run build` la construit après Plbls (`vite.solo.config.ts`) dans `dist/solo/pellicule`, avec des adresses toutes relatives : la même image la sert au chemin de la variable `PELLICULE_APP_CHEMIN` (vide = pas servie), lue au démarrage, avec le `config.js` et la session de Plbls. Changer le chemin ne demande ni code ni nouvelle image. Si la PWA de Plbls est déjà installée, Chrome ne propose pas l'installation : passer par le menu du navigateur. Fait : Pellicule.
- `src/lib/platform.ts` : interface `Platform` (connexion, mises à jour, notifications, partage natif, raccourci global, espaces, emplacements d'interface…) et objet `platform` que tout le frontend appelle. Le frontend ne teste jamais la plateforme (`isDesktop`, agent, `__TAURI_INTERNALS__`) : chaque plateforme fournit son code. Chaque plateforme (`plateforme/` pour le web, `apps/estompe/windows/` et `apps/estompe/android/` à la racine du dépôt) a un `src/platform.ts` qui exporte son `platform` ; le mode de build choisit lequel (`@platform`, alias Vite) : `vite build` (web), `--mode windows`, `--mode android` (URL de production lues dans `plbls.env` à la racine du dépôt). `src/platform-init.ts`, premier import de `main.ts`, l'installe. Le code partagé par les deux apps Tauri (OAuth PKCE, `native_fetch`, journal debug) est dans `apps/estompe/crates/core/ts/`.
- Un nouveau comportement propre à une plateforme : ajouter une capacité optionnelle à `Platform` (absente = rien à faire), l'implémenter dans le dossier concerné, jamais un `if` dans `src/`. Une page de réglages entière propre à une plateforme passe par `slots.settingsPages` : chaque entrée (`id`, `label`, `icon`, `badge`, `index` pour la recherche, `visible()`, `page`) devient un onglet des paramètres après ceux du cœur, ouvert par `openSettings(id)`. Les tests de `plateforme/`, `apps/estompe/windows/`, `apps/estompe/android/` et `apps/estompe/crates/core/ts/` tournent avec ceux du frontend (`npm test`).
- `src/blocks/<nom>` : un dossier par bloc optionnel (composants, état, tests), avec les noms et dépendances des blocs du backend (`registry.ts`). Le serveur annonce les blocs actifs dans `blocks` de `GET /me` ; `app.on('<nom>')` masque l'interface d'un bloc désactivé ou dont une dépendance l'est. Un nouveau bloc : l'ajouter à `BLOCKS` (le test échoue pour un dossier non déclaré).
- `src/components`, `src/views` : interface du cœur. Avant d'y écrire un élément : chercher dans `@plbls/ui-svelte`, adapter ce qui existe, et passer dans la lib ce qui est fait deux fois ([« Avant de créer »](../../packages/ui-svelte/README.md#avant-de-créer)).
- Micro du vocal (`src/lib/micprocessor.ts`) : en réduction de bruit « Renforcée » (par défaut), DeepFilterNet3 (paquet npm `@lofcz/deepfilternet-web`, MIT ou Apache-2.0, modèle intégré au WASM de 34 Mo, 12,8 Mo en gzip), chargé à la demande depuis le site lui-même, jamais depuis un CDN, et compilé une fois par session. Son worklet (`deepfilter.worklet.ts`) ajoute un `TextDecoder` minimal, absent du contexte d'un AudioWorklet. Il exige un `AudioContext` à 48 kHz : à une autre fréquence, ou si le WASM ne se charge pas, RNNoise (`@sapphi-red/web-noise-suppressor`) le remplace, ce que le journal de débogage indique (`vocal`). Le WASM n'est pas précaché par le service worker.
- Écho du vocal : l'annulation d'écho du navigateur ne retire que le son joué sur la sortie qu'elle surveille. LiveKit n'applique pas à son `AudioContext` la sortie passée à la création de la salle, donc `join` la réapplique avec `switchActiveDevice` une fois connecté ; sans cela, le son sort par la sortie par défaut et l'écho n'est plus retiré.
- `src/fonts/twemoji.woff2` : police couleur des emojis (famille `Estompe Emoji`, `src/styles/emoji.css`), placée après la police de texte et avant celle du système, pour que tous les appareils affichent les mêmes emojis, y compris ceux que la police du système n'a pas (drapeaux, emojis récents sous Windows). C'est Twemoji 15.0.3 au format COLR (paquet npm `twemoji-colr-font`, OFL-1.1 ; dessins de Twitter sous CC-BY 4.0), où chaque ligature qui contient `U+FE0F` a une copie sans ce caractère : Chromium retire `U+FE0F` avant de composer le texte, sans quoi les touches (1️⃣) et les séquences genrées ou de drapeaux s'affichent en morceaux. Pour une nouvelle version, refaire cette copie avec fontTools (`GSUB`, sous-tables de ligatures), puis vérifier dans Chromium que chaque emoji de `emoji-data.json` s'affiche en un seul glyphe.
- Navigation (`views/Shell.svelte`) : le rail (`ServerRail`) liste, avec leurs noms, les services (messages privés, Entracte, Stats, Tirelire, Régie,
  espaces de plateforme, administration) puis les serveurs. À côté, le panneau (`SidePanel`) montre partout la navigation
  de ce qui est ouvert : salons d'un serveur, messages privés, onglets d'un service (`ServiceNav`, liens de `ongletsService` de `lib/ongletsservice.ts` :
  `rubriques`, `liensSablier`, `LIENS_REGIE`, `ONGLETS`) ou menu d'un espace de plateforme. La liste des services vient de `servicesNav` (`lib/servicesnav.ts`) ; `quoi` est le mot affiché à côté du nom.
  Dans un service, dans l'administration et sur l'accueil, chaque page commence par le même en-tête : `Entete`, posé une fois par le service, rend `EntetePage` de `@plbls/ui-svelte`
  avec le nom de la page (celui de son onglet par défaut), la recherche puis l'action principale ; sans recherche propre, le champ ouvre la recherche globale. Une page ouverte
  dans le service complète cet en-tête (titre, retour, détail, outils, recherche, action) avec `completerEntete(() => ({ … }))` de `lib/entete.svelte.ts` ; la coquille donne
  le bouton du menu et la recherche globale avec `poserEntete`. Sous 720 px, une loupe ouvre la recherche dans la bande et l'action passe en bas de l'écran.
  Le bouton du rail le replie en icônes, mémorisé dans `prefs.menuReplie` (déplié au départ), avec une transition de vue (`animerRail` : le rail, le panneau et le contenu sont
  nommés le temps de l'animation par `data-rail-anim`, sans animation si l'API manque ou si le mouvement est réduit).
  Au-dessus de 900 px, Paramètres › Apparence › Navigation (`prefs.navigation`, `ModeNav` de `lib/rail.ts`) choisit entre `classique` (ci-dessus) et `espaces`, où les services deviennent
  des onglets d'une barre en haut (`EspacesBarre`, onglet « Discussions » pour la messagerie, `data-espaces` sur `.app`) et le rail ne garde que messages privés et serveurs.
  Sous 900 px, un seul menu, le tiroir : services en grille, puis messages privés et serveurs, chacun avec un chevron qui déplie ses salons sur place
  (`SidePanel` avec `integre`, couleurs du rail par ses jetons, pas de panneau à côté : `data-sans-panneau` sur `.app`). La barre d'onglets (Accueil, Menu, Recherche, Moi) reste affichée partout sauf dans une
  conversation ou un salon, et se retire pendant la saisie (`gabarit.css`) ; `--bas` donne la marge basse à laisser sous un élément collé en bas.
  Le nombre de messages non lus (`app.totalNotifs`) est rappelé sur l'onglet Accueil et sur le bouton du menu (`nonLus` d'`EntetePage` et de `BoutonIcone`).
- Accueil (`views/HomeView.svelte`) : messages à rattraper (mentions et messages privés d'abord, avec `last_message` de `GET /dms`), vocaux en cours, choses à traiter (`ATraiter`),
  reprise d'un film, d'une note, d'un voyage ou d'un album (`lib/reprendre.svelte.ts`), conversations.
- Compte sans messagerie : la phase `sections` garde la même coquille (`Shell`), sans WebSocket ni route de la messagerie. Un seul service accordé s'ouvre directement ; sinon l'accueil les liste.
- Administration (`#/admin/<section>`, `components/AdminSpace.svelte`, sections de `lib/admin.ts`), pour le droit `admin` de `GET /me` (rôle `administrateur`) : statistiques, serveurs, badges, nouveautés, évènements, messages de Plbls, limites, journal et erreurs de la messagerie. Le reste (droits, suspension d'un compte, signalements, déploiement, surveillances, NAS, médias, journaux) est dans Tanière ([`docs/taniere`](../../docs/taniere/README.md)) : l'app n'en garde que le lien du panneau et son nombre (`src/lib/atraiter.svelte.ts`, `config.taniereUrl` : `TANIERE_URL`). [`web/taniere`](../taniere/README.md) réutilise des fichiers de `src` par l'alias `$plbls`.
- Signalements (`src/sections/signalements`) : envoyés directement à la porte publique de Tanière (`TANIERE_PUBLIC_URL`, `POST /api/signalements`, puis une image par requête sur `/api/signalements/{id}/captures`), et relus dans les réglages, « Mes signalements ». Sans `config.taniereApiUrl`, le bouton n'ouvre rien.
- `src/sections/entracte` : section Entracte (films et séries, API à part, [`docs/entracte`](../../docs/entracte/README.md)). L'app est
  celle de plbls.fr : la messagerie d'Estompe et Entracte en sont deux sections, chacune affichée selon les permissions. Au démarrage,
  `GET /me` d'Estompe et `GET /me` d'Entracte disent ce que la personne a : Entracte seul ouvre la phase `sections`, les deux affichent l'onglet Entracte dans la messagerie. `filmsApi` lit l'API
  d'Entracte (`entracteUrl` : `ENTRACTE_PUBLIC_URL` de l'image, `VITE_ENTRACTE_URL` au build des apps) ; sans elle, ni section Entracte ni
  salon cinéma. La bibliothèque, la fiche et le lecteur (`Film*.svelte`, `films.ts`) servent aussi au salon cinéma.
  Badges (`#/films/badges`, `FilmBadges`) : films, saisons et séries réellement regardés (`GET /badges`), filtrés par genre ; un badge ouvre
  `FilmBadgeCarte` : l'animation (`FilmBadgeAnimee`), l'envoi dans une conversation (`FilmBadgeEnvoi`, seulement en phase `ready` :
  messages privés et salons texte où l'on peut écrire ; le message porte l'étiquette, le titre et le lien `lienBadge`,
  `#/films/badge/<clé>`) et, avec Sablier, « Afficher sur mon profil » (`PUT /sharing`). Pas de partage hors de l'app.
  `#/films/badge/<clé>` ouvre la carte de son propre badge, sinon la fiche du titre. `badges-anim.ts` : les cinq styles
  (`ticket`, `polaroid`, `pellicule`, `generique`, `amorce`, `dessinerBadge(ctx, style, badge, affiche, palette, polices, t)`, canevas
  1080 × 1350), `styleDe` (style stable par titre), `paletteDe` (couleurs tirées d'une vignette de l'affiche, teinte du titre sans
  affiche). `FilmBadgeAnimee` charge l'affiche une fois par titre, attend les polices de l'app, joue l'animation quand la carte est
  visible (`IntersectionObserver`), propose « Rejouer », et peint la dernière image avec `prefers-reduced-motion`. Dans une
  conversation, `LinkCard` affiche cette animation pour `entracte_badge` de l'aperçu, et le lien vers la fiche si le lecteur a Entracte. `FilmBadgeLigne` (titre lu dans Entracte, mis en cache) sert aussi au réglage de partage et au profil.
  « Épisode suivant » (lecteur et salon cinéma) paraît dès le début du générique de fin détecté par Entracte (`outro`, `atCredits`),
  à défaut dans les deux dernières minutes (`NEXT_BEFORE_END` ; toujours ainsi pour les titres téléchargés) et envoie
  `POST /titles/{id}/outro-skipped`, comme « Passer l'intro » envoie `intro-skipped`.
- `src/sections/sablier` et `src/lib/battement.ts` : temps d'utilisation (Sablier, service de stats à part, [`docs/sablier`](../../docs/sablier/README.md)).
  `sablier.ts` : client de l'API (`me`, `battre`) ; `sablierUrl` : `SABLIER_PUBLIC_URL` de l'image, `VITE_SABLIER_URL` au build des apps ; sans elle,
  aucun battement. Dès qu'une session est ouverte (`sessionOuverte`, quelle que soit la phase : messagerie, sections seules, administration,
  activation, accès refusé) et quelle que soit la section, `App.svelte` lance `suivreUtilisation` : `POST /heartbeat` aussitôt puis toutes les
  `heartbeat_seconds` de `GET /me` de Sablier (30 s par défaut), seulement tant que la page est visible (`visibilityState`) **et** a le focus
  (`document.hasFocus()`). Masquage, perte du focus, `pagehide` ou `freeze` retirent le minuteur aussitôt ; le retour envoie un battement puis
  reprend le cycle. Le battement porte la plateforme (`platform.id()` : `web`, `pwa`, `windows`, `android`) et la section déduite de la route
  (`sectionDe` : `messagerie`, `entracte`, `sablier`, `admin`, `autre`). Un échec (réseau, 401, 5xx) est ignoré : ces appels
  passent l'option `discret` de `requestAt`, sans seconde tentative ni perte de session, et le battement suivant part à son heure.
  **Section Stats** (`#/stats[/<sous-section>[/<id>[/<détail>]]]`, route `stats`) : affichée selon `GET /me` de Sablier (`permissions.access`, lu au démarrage
  par `app.loadSablier` : `app.sablierMe`, `app.stats`) ; `/me` en échec ou Sablier absent : pas de section, rien d'autre ne change. Entrée dans le
  rail (`ServerRail`), onglets dans `ServiceNav`, coque `SablierSpace` :
  - `#/stats` : `SablierJeu`, « Mes stats », de haut en bas : les stats par domaine (`SablierPeriode` : semaine par défaut, mois, année,
    tout, périodes précédentes ; une `SablierCarte` par domaine, `SablierAttente` tant que les chiffres de la période choisie ne sont pas
    lus ; en semaine, l'écart avec la semaine d'avant et des barres `SablierBarres` à toucher), `SablierSerieJours` (jours d'affilée,
    record, calendrier des quatre dernières semaines et sa légende), `SablierActivite` (douze derniers mois en deux demi-années, un jour
    touché donne sa durée), « Presque là » (les trois trophées les plus proches). `SablierAnnonce` : une seule fenêtre à la fois, un
    trophée, ou tous les trophées à annoncer ensemble, ou le récap disponible (proposé une fois par appareil).
  - `#/stats/trophees` : `SablierCollection` : « Débloqués » (les terminés d'abord), « En cours », « Tous », recherche dans l'en-tête, une
    carte par trophée (médaille à la matière du palier atteint, anneau d'avancement vers le suivant). L'ouvrir marque les trophées vus.
  - `#/stats/recaps` : `SablierRecaps`, liste des récaps ; `#/stats/recaps/<id>` : `SablierRecap`, le récap en histoire, plein écran
    (flèches, Début, Fin, Échap ; moitiés gauche et droite ; balayage).
  - `#/stats/partage` : `SablierPartage` : l'aperçu de sa fiche (`SablierProfil`), et « Ajouter une stat » qui ouvre une fenêtre de
    choix : stats en `Puce` groupées par service, trophées sur leur médaille, badges d'Entracte en interrupteurs (`PUT /sharing` à chaque
    choix, l'aperçu est relu), puis
    `SablierDonnees` : export (`GET /export` lu en blob par `fichierAt` de `lib/api.ts`, enregistré sous le nom de `Content-Disposition`
    par un lien `download`, comme les autres exports de l'app), effacement (`DELETE /data`, après la confirmation partagée `ConfirmModal`
    où il faut écrire EFFACER ; l'état de la section est ensuite remis à zéro et la section rouverte), journal « qui a consulté mes
    stats » (`GET /views`, absent s'il est vide).
  - `#/stats/admin[/<onglet>[/<id>]]` : `SablierAdmin`, seulement avec `permissions.admin` (sinon la route rend « Mes stats »).
    Onglets `personnes` (`SablierAdminPersonnes` : liste, recherche locale, personnes sans compte, avertissement quand l'annuaire est
    `local`), `personnes/<sub>` (`SablierPersonne` : les mêmes cartes, séries, trophées et récaps que la section, lus par les routes
    `/admin/people/{sub}/…` ; bandeau « consultation notée au journal », absent pour ses propres stats ; salon que l'admin ne voit pas :
    « salon supprimé ou inaccessible »), `totaux` (`SablierAdminTotaux`), `journal` (`SablierAdminJournal`, pages « Plus anciens »),
    `trophees` (`SablierAdminTrophees` : liste, activation), `trophees/nouveau` et `trophees/<id>` (`SablierTropheeEdition`). L'effacement
    des données d'une personne passe par la même confirmation EFFACER (`effacement.ts`).
  - Profil : `SablierProfil` dans `ProfileModal`, si Sablier est configuré et que le lecteur a `sablier:access` ; il rend ce que
    `GET /profiles/{user}` sert pour l'identifiant Estompe de la personne, badges d'Entracte compris (le sien aussi, donc depuis un message privé), et rien
    si c'est vide ou en échec. Le front ne connaît le `sub` d'aucune autre personne.
  - Logique pure, testée à part : `formats.ts` (durées, nombres, jours), `periodes.ts` (bornes et navigation : ni avant `first_day`, ni après
    la période en cours), `stats.ts` (ce qu'une carte affiche : une stat nulle n'a pas de ligne, `{access: false}` donne la carte courte au
    cadenas (aucune carte pour Virage), un domaine vide une carte qui renvoie vers une période plus large qui a des données ; noms des salons lus dans `app.details`,
    « salon supprimé » sinon ; séries ; trophées ; `collection` et `matiereDe` pour la vitrine ; `grilleActivite` et `quatreSemaines` pour
    les deux calendriers), `recap.ts` (écrans du récap rédigés depuis les totaux et `highlights`, écran sans rien à
    dire sauté ; rangement de la liste), `admin.ts` (noms et filtres des listes, lignes du tableau des trophées, formulaire d'un trophée :
    `versRequete` valide comme le serveur et rend le corps du `POST`, ou les seuls champs changés pour le `PATCH` ; durées saisies en
    heures et envoyées en secondes, distances en kilomètres et envoyées en mètres). `essais.ts` : jeux d'essai des tests.
  - `sablier.ts` : `sablierApi` (routes de la personne), `adminApi` (routes `/admin/…`), `lecturesDe(sub)` (les lectures d'une
    personne par les routes d'administration, de même forme que celles de `sablierApi`).
  - `sablier.svelte.ts` : `NavigationPeriode` (période, date, bornes ; sert aussi aux totaux) et l'état (`sablier`, classe `EtatSablier`,
    client et horloge injectables ; troisième argument `consultation` pour la vue d'administration : ni annonce, ni `/unseen`, ni
    `POST /seen`). `admin.svelte.ts` : liste des personnes de l'administration (`admin`). `ouvrir` charge trophées, séries, activité par jour
    (`GET /usage?period=year` de l'année en cours, et de la précédente si le premier jour d'activité la précède ; pas en consultation ;
    un échec masque les calendriers sans bloquer la section), stats et non vus ; `choisir`, `reculer`, `avancer`, `aller` rechargent tous les domaines (la semaine lit aussi la précédente, pour l’écart) ; `tropheesVus` et `lireRecap` envoient `POST /seen`
    puis relisent `/unseen` (pastille du rail et de la navigation : `sablier.pastille`, `sablier.nonVus`) ; `chargerRecaps`,
    `chargerPartage`, `partager`. Sablier injoignable : `erreur` et l'écran `SablierErreur` avec « Réessayer », le reste de l'app continue.
  - Styles : `src/styles/sablier.css` (classes `sab-*`, jetons de l'app, requêtes de conteneur). Icônes des trophées : noms d'`Icon.svelte`,
    `trophee` en repli pour un nom inconnu (`SablierMedaille`).
- `src/sections/tirelire` : section Tirelire (dépenses tirées des relevés de compte ou de la banque reliée, API à part : service `tirelire`, permission `tirelire:access`),
  `#/tirelire[/<écran>[/<id>]][?periode=<id>]`, route `tirelire`. Affichée selon `GET /me` de Tirelire (`permissions.access`, lu au démarrage
  par `app.loadTirelire` : `app.tirelireMe`, `app.tirelire`) ; `/me` en échec ou Tirelire absent : pas de section, rien d'autre ne change.
  `tirelireUrl` : `TIRELIRE_PUBLIC_URL` de l'image, `VITE_TIRELIRE_URL` au build des apps ; sans elle, pas de section. Entrée dans le rail
  (`ServerRail`).
  - Navigation : quatre onglets (Mois, Évolution, Abonnements, Importer, `vues.ts`) dans `ServiceNav`. Cibles tactiles de 44 px au moins, thèmes clair et sombre.
  - `#/tirelire` (période la plus récente) et `#/tirelire/mois/<id>` : `TirelireAccueil` (`GET /summary`, et celui de la période précédente pour
    l'écart par catégorie, que le service ne donne pas). Navigation ‹ période › (`GET /periods`), anneau `TirelireAnneau` (SVG, un segment par
    catégorie, segment hachuré « à confirmer », `role="img"` décrit en toutes lettres) avec au centre le total et l'écart avec la période
    précédente, tableau catégorie / montant / écart (hausse en rose, baisse en bleu). Toucher une ligne met son segment en avant et affiche
    son montant au centre, toucher l'anneau revient au total, « Voir les opérations » mène au détail. Carte « N € à confirmer · Classer »
    vers les questions, revenus et épargne, lien vers le réglage des périodes. Sans relevé ni compte synchronisé (`GET /accounts`,
    `synced_through`) : écran de premier lancement.
  - `#/tirelire/questions` : `TirelireQuestions` et `TirelireCarte` (`GET /questions`, rechargé à chaque ouverture), une carte par opération :
    progression, commerçant, date, montant, raison, deux choix (la suggestion du service puis la catégorie la plus dépensée de la période la
    plus récente, sinon un repli fixe), « Autre catégorie », case « Toujours me demander pour ce commerçant » (cochée pour un commerçant
    ambigu : `POST /questions/{id}` en portée `operation`, et `PATCH /merchants/{id}` `ambiguous: true` s'il ne l'était pas ; décochée :
    portée `merchant`, ses autres cartes disparaissent). Écran final « Tout est classé ». L'import y mène quand il reste des questions.
  - `#/tirelire/categorie/<clé>?periode=<id>` : `TirelireCategorie` (`GET /summary/categories/{key}`), total, part et moyenne des 3 périodes
    complètes précédentes (`GET /history`), opérations par jour ; toucher une opération ouvre le choix de sa catégorie, pour elle seule ou tout
    le commerçant (`PUT /operations/{id}/category`).
  - `#/tirelire/evolution` : `TirelireEvolution` (`GET /history`), barres des 12 périodes, moyenne des périodes complètes en pointillés,
    période en cours plus claire ; toucher une barre affiche son montant et un lien vers cette période ; « ce qui a le plus bougé » compare
    la moitié récente des périodes complètes à la moitié ancienne (10 € par mois au moins).
  - `#/tirelire/abonnements` : `TirelireAbonnements` (`GET /subscriptions`), total mensuel et annuel, groupes « Chaque mois » et « Chaque année ».
  - `#/tirelire/import` : en tête, `TirelireBanque` (masquée si `GET /bank/links` répond `enabled: false` sans liaison) : banques reliées
    (état, dernière synchronisation, fin de l'accès, comptes), « Synchroniser » (`POST /bank/links/{id}/sync`), « Reconnecter » pour un accès
    expiré ou révoqué, « Délier » après confirmation, choix d'une banque avec recherche (`GET /bank/banks`) puis `POST /bank/links` : le lien
    d'autorisation s'ouvre dans l'onglet sur le web, dans le navigateur du système dans les apps (`banque.ts`, `ouvrirLien`). La banque
    renvoie sur `#/tirelire/import?banque=<issue>` : message, paramètre retiré de l'adresse, et pour `liee` attente de la première
    synchronisation. Puis `TirelireImport` et `TirelireFichier`, dépôt de PDF envoyés par lots (`envoi.ts` : 24 fichiers et 31 Mo au plus par
    envoi, plus de 8 Mo refusé sur place), résultat par fichier (importé, déjà importé, refusé avec le détail du contrôle), relevés importés
    avec suppression. `#/tirelire/reglages` : `TirelireReglages` (`GET` et `PUT /settings` : calendaire, jour fixe de 1 à 28, jour de la paie).
  - `api.ts` : tous les appels et types de l'API, messages d'erreur. `calculs.ts` : calculs purs (écarts, arcs de l'anneau, périodes voisines,
    moyennes, abonnements, file des questions). `formats.ts` : montants en centimes entiers (au centime ou arrondis à l'euro), écarts, dates
    `AAAA-MM-JJ` lues en UTC. `tirelire.svelte.ts` : état (`tirelire`, classe `EtatTirelire`, client injectable). `essais.ts` : jeux d'essai
    inventés. Styles : `src/styles/tirelire.css` (classes `tir-*`, jetons de l'app ; une couleur fixe par catégorie, `--tir-<clé>`, en clair et en sombre).
- `src/sections/griffon` : section Griffon (notes en Markdown étendu, API à part : service `griffon`, permission `griffon:access`,
  [`docs/griffon`](../../docs/griffon/README.md)), `#/griffon[/<vue>[/<id>]]`, route `griffon`. Affichée selon `GET /me` de Griffon ;
  `griffonUrl` : `GRIFFON_PUBLIC_URL` de l'image, `VITE_GRIFFON_URL` au build des apps ; sans elle, pas de section. Entrée dans le rail
  (`ServerRail`), panneau `GriffonNav` (Notes, Partagées, Corbeille, arbre des dossiers `GriffonArbre`, partagés avec moi, tags), dans `SidePanel` sur ordinateur et dans le menu au téléphone.
  - `GriffonSpace` : recherche ; vues accueil, dossier, note, tag,
    recherche, partages, corbeille et lien `[[Titre]]` (`vues.ts`). Sous 760 px, le panneau devient un tiroir.
  - `GriffonNote` : fil d'Ariane, titre, tags, éditeur, rétroliens, menu (déplacer : `GriffonDeplacer`, partager : `GriffonPartage`,
    exporter en Markdown, corbeille) et bouton de dictée.
  - `GriffonEditeur` : éditeur riche bâti sur Tiptap (ProseMirror), chargé à part (`import()` dans `GriffonNote`) ; le Markdown reste
    la source. `schema.ts` décrit les nœuds de Griffon (liens `[[…]]`, échéances, encadrés, inclusions, aperçus de liens, images
    jointes, surlignage `==…==`, notes de bas de page `[^n]`, HTML gardé en bloc brut) et convertit Markdown ↔ document (`versDoc`, `versMarkdown`, testé aller-retour) ;
    `vuesNoeuds.ts` dessine ces nœuds, `diagrammes.ts` affiche le rendu Mermaid sous chaque bloc ```` ```mermaid ```` (Mermaid chargé
    par `import()` au premier diagramme), `extensionsEditeur.ts` ajoute les tags, les raccourcis de saisie (`[ ]`, `📅 date`, `[[…]]`, `[^n]`) et
    les suggestions (« / », `[[`, `#`), `commandes.ts` liste les commandes du menu « / ». Poignée de bloc (ajout, glisser-déposer,
    transformer, dupliquer, supprimer), bulle de mise en forme sur la sélection, barre d'outils au-dessus du clavier sur écran tactile.
    `GriffonImage` affiche les fichiers joints ; `rendu.ts` surligne les résultats de recherche.
  - Hors ligne : `depot.ts` (IndexedDB par compte), `file.ts` (file des écritures rejouée au retour du réseau), `griffon.svelte.ts`
    (état, synchronisation `GET /sync`, copies de conflit signalées).
  - Styles : `src/styles/griffon.css` (classes `grf-*`).
- `src/sections/pellicule` : section Pellicule (photos et vidéos, API à part : service `pellicule`, permission `pellicule:access`).
  Affichée selon `GET /me` de Pellicule (service inscrit au socle par `service.ts`) ; `pelliculeUrl` : `PELLICULE_PUBLIC_URL` de l'image, `VITE_PELLICULE_URL`
  au build des apps ; sans elle, pas de section. Routes `#/pellicule[/favoris|archive|corbeille|albums|album/<id>]`, entrée du rail et onglets dans `ServiceNav`.
  - `PelliculeSpace` : barre (ou barre de sélection), planche par jour (`PelliculeGrille`, pages suivantes au défilement), visionneuse
    (`PelliculeVisionneuse` : favori, rotation, album, archive, original, corbeille, informations, flèches et Échap), albums (`PelliculeAlbums`,
    partage par e-mail en lecture ou ajout : `PelliculePartage`), corbeille de 30 jours, import (`PelliculeImport` : fichiers, dossier, glisser-déposer).
  - `PelliculeImage` charge les miniatures et aperçus à l'approche de l'écran : URL directe sur le web (cookie), blob par `fetch` avec le jeton
    dans les apps (`<img>` n'envoie pas l'en-tête Bearer), six requêtes à la fois.
  - `envoi.ts` : empreinte SHA-256 calculée par morceaux (`sha256.ts`, WebCrypto ne sait pas hacher un flux), annonce, envoi par morceaux de 8 Mio
    depuis la position du serveur (reprise), nouvel essai après une coupure. `pellicule.svelte.ts` : listes par filtre, albums, file d'import.
  - Styles : `src/styles/pellicule.css` (classes `pel-*`).
- `src/sections/escale` : section Voyages (préparer un voyage en voiture en France, API à part : service `escale`, permission `escale:access`,
  [`docs/escale`](../../docs/escale/README.md)). Affichée selon `GET /me` d'Escale (`app.escale`, `loadEscale`) ; `escaleUrl` : `ESCALE_PUBLIC_URL` de l'image,
  `VITE_ESCALE_URL` au build des apps ; sans elle, pas de section. Routes `#/voyages` (liste), `#/voyages/v/<id>` (éditeur : carte et panneau d'étapes),
  `#/voyages/v/<id>/feuille` (feuille de route), `#/voyages/vehicules` et `#/voyages/partage/<id>?m=<message>` (lecture seule) ; entrée « Voyages » du rail
  et onglets dans `ServiceNav`. `api.ts` : types du contrat et client sur l'API d'Escale.
  - Carte : MapLibre GL JS chargé par `import()` (jsdom n'a pas de WebGL), worker du build CSP (`setWorkerUrl`). Fond Plan IGN servi par la Géoplateforme
    (`https://data.geopf.fr/`), style hébergé dans `public/voyages/plan-ign.json` ; `style-ign.ts` en tire la variante sombre selon le thème (changement suivi sur `data-theme`
    et `prefers-color-scheme`). Recherche d'adresse : géocodage de la Géoplateforme (`geocodage.ts`). La logique testée vit dans des modules purs (polyline, géométrie,
    formats, style, liens GPS, feuille de route).
  - Partage : un message texte contenant le lien `#/voyages/partage/<id>` (`lien.ts`) s'affiche en `VoyageCard` (aperçu SVG du tracé, sans tuile, étapes, jours,
    distance, durée, coûts) à la place de l'aperçu de lien ; la card disparaît si l'API refuse.
  - Sur la route : export par jour vers les apps GPS (liens d'itinéraire, GPX) ; chaque voyage calculé est gardé dans IndexedDB par compte (`depot.ts`), avec un index
    lisible au démarrage : sans réseau, l'app s'ouvre aussi en phase `offline` quand des feuilles de route sont gardées, et `OfflineView` les liste. La carte demande le réseau.
  - Styles : `src/styles/voyages.css` (classes `voy-*`).
- `plateforme/` : plateforme web (son `src/` et l'image nginx). Hors de `web/estompe/` : `apps/estompe/windows/` et `apps/estompe/android/` (coques Tauri, chacune avec son `src-tauri`), `apps/estompe/crates/core` (commandes Rust communes aux deux), `.version` à la racine (version de chaque élément d’Estompe et des services : api, web, windows, android, security, aegis…).
- `plateforme/docker` : image nginx. Une même image sert tous les environnements : `API_URL`, `GATEWAY_URL`, `VOICE_URL`
  (et `KEYCLOAK_ISSUER` pour l'app Windows, `ENTRACTE_PUBLIC_URL` pour Entracte, `SABLIER_PUBLIC_URL` pour Sablier, `TIRELIRE_PUBLIC_URL` pour Tirelire, `GRIFFON_PUBLIC_URL` pour Griffon, `PELLICULE_PUBLIC_URL` pour Pellicule, `ESCALE_PUBLIC_URL` pour Escale, `TANIERE_URL` pour le lien vers Tanière, `TANIERE_PUBLIC_URL` pour les signalements et le nombre en attente) sont lus au démarrage du conteneur et génèrent `config.js` et la CSP.
  `connect-src` et `media-src` n'autorisent que ces hôtes (API, WebSocket, LiveKit, Entracte, Régie, Sablier, Tirelire, Griffon, Escale, gateway), plus `https://data.geopf.fr` dans `connect-src` et `img-src` pour la carte des voyages : un fichier vidéo ou un flux HLS
  hébergé ailleurs ne se lit pas dans « Regarder ensemble » ni dans le salon Vidéos. Les apps Windows et Android ont la même règle
  (`tauri.conf.json`) et n'ouvrent dans le navigateur système que les liens `https:`, `mailto:` et `tel:`. Elles partagent les liens (invitations, voyages, badges) vers `WEB_PUBLIC_URL` de `plbls.env`
  (`config.webUrl`, `lienPublic`) et non vers leur origine `tauri.localhost` ; le front web garde son origine. Les en-têtes de sécurité
  (`estompe-headers.inc`) s'appliquent aussi à `/updates/` et `/healthz` ; HSTS relève du proxy TLS, cette image ne le pose pas.

## Atelier

L'Atelier (`#/atelier`) laisse chacun proposer une modification de Plbls : choisir une page dans une copie, la modifier (textes, styles, blocs,
dessin), puis envoyer l'idée. Rien n'est à redessiner quand l'interface change : la copie est le build lui-même.

- **Construction** : à la fin de `npm run build` (web seulement), `atelier/construire.mjs` écrit `dist/atelier/`. `web.html` reprend `index.html` du build
  et charge les mêmes fichiers de `/assets/` ; `windows/` est un second build, pour Clips et l'IA locale. Ignoré pour les e2e, sauf `e2e:atelier`.
- **Données** : `atelier/copie/copie.js` remplace dans la copie le réseau (`fetch`, `WebSocket`, images) et le stockage du navigateur. Les réponses sont
  enregistrées dans `atelier/copie/donnees/*.json`, inventées, sans rien de réel. `vivant.js` joue les vocaux, les films et le dessin ;
  une importmap remplace LiveKit par `faux-livekit.js`. Une page qui appelle une nouvelle route de l'API a besoin d'une réponse dans `donnees/`.
- **Pages et blocs** : la liste des pages est dans `atelier/pages.js`, celle des blocs dans `atelier/catalogue.js`. `atelier/atelier.test.ts` échoue si un espace
  n'a aucune page, ou si un composant de `@plbls/ui-svelte` n'est pas proposé. On peut aussi atteindre une page absente de la liste en naviguant dans la copie.
- **Gestes** : tout se fait sur la page (`atelier/atelier.js`, calculs dans `glisser.js`). Glisser un élément l'insère là où une barre rose s'affiche, sinon il reste où on le
  lâche (Alt pour ne jamais l'insérer) ; les poignées l'étirent ; un double-clic, ou un second toucher, écrit dedans ; un bloc se glisse depuis le panneau.
  Clavier : flèches, Suppr, Ctrl+D, Ctrl+Z.
- **Envoi** : l'outil tourne dans une iframe et passe l'idée à `src/sections/atelier/AtelierSpace.svelte`, qui crée un signalement de catégorie `interface`
  avec une image avant, une image après, et dans les logs le détail de chaque changement avec son fichier source. Il se lit dans Administration > Signalements ; son auteur
  le suit dans Paramètres > Signalements. Même limite que les signalements : cinq par heure.
- **Sécurité** : `/atelier/` a sa propre CSP (`plateforme/docker/40-estompe-config.sh`), sans accès à l'API. Les apps natives l'ouvrent depuis plbls.fr.

`npm run e2e:atelier` envoie une idée, puis ouvre et modifie chaque page de la copie.

## Tests de bout en bout

`npm run e2e` (Rust requis) démarre PostgreSQL, un vrai LiveKit, le vrai backend et le build du front, puis pilote Chromium
(`e2e/chat.spec.ts` et `e2e/messagerie/*.spec.ts`). PostgreSQL et LiveKit tournent dans Docker ; sans Docker, donner
`E2E_DATABASE_URL=postgres://…/estompe` (base jetable, recréée à chaque lancement, `psql` requis) et `E2E_LIVEKIT_BIN=<binaire livekit-server>`.
`CHROMIUM_PATH` choisit le navigateur, `E2E_LOGS=1` affiche les journaux du backend.
Le micro et la caméra sont factices (injectés dans la page). Si Chromium ne démarre pas faute de bibliothèques système, lancer un
navigateur dans Docker : `docker run --network host -v ~/.cache/ms-playwright:/ms -e PLAYWRIGHT_BROWSERS_PATH=/ms mcr.microsoft.com/playwright:v1.50.0-noble sh -c "cd /tmp && npm i playwright-core@<version> && npx playwright-core run-server --port 3111 --host 127.0.0.1"`
puis `PW_TEST_CONNECT_WS_ENDPOINT=ws://127.0.0.1:3111/ npm run e2e`.

`npm run e2e:entracte` (`playwright.entracte.config.ts`, `e2e/entracte.spec.ts`) construit le front avec des API fictives et les simule
dans la page : il vérifie les trois profils (Entracte seul, Estompe seul, les deux).
`npm run e2e:sablier`
(`playwright.sablier.config.ts`, `e2e/sablier.spec.ts`, faux Sablier et fausse API d'Estompe dans `e2e/faux-sablier.ts`, horloge du navigateur
fixée) vérifie la section Stats : permissions, périodes, récap au clavier et au toucher, pastille, partage et profil, export (fichier
téléchargé comparé à celui du serveur), effacement, parcours d'administration, Sablier arrêté, axe. `npm run e2e:tirelire`
(`playwright.tirelire.config.ts`, `e2e/tirelire.spec.ts`, faux Tirelire dans `e2e/faux-tirelire.ts`) vérifie la section Tirelire : permission, Tirelire arrêté,
premier lancement et import (les trois issues, refus au contrôle) qui mène aux questions, accueil (périodes, anneau, écarts), détail d'une catégorie et
reclassement, questions (case « toujours me demander », autre catégorie, écran final), évolution, abonnements, réglage des périodes, suppression d'un relevé,
écran de 390 px sans débordement ni cible de moins de 44 px, axe en clair et en sombre ; `TIRELIRE_CAPTURES=<dossier>` y enregistre les captures des écrans. `npm run e2e:pellicule`
(`playwright.pellicule.config.ts`, `e2e/pellicule.spec.ts`, fausse API dans `e2e/faux-pellicule.ts`) vérifie la section Pellicule : permission, planche par jour
et pages suivantes, visionneuse au clavier, favori, archive, sélection, nouvel album, partage, corbeille et restauration, import par morceaux (déjà présents, formats refusés). `CHROMIUM_PATH` désigne un Chromium déjà installé
si la version de Playwright n'a pas le sien. `npm run e2e:cinema` (`playwright.cinema.config.ts`, `e2e/cinema.spec.ts`) vérifie le mode cinéma du salon cinéma
sur un écran de téléphone, en portrait et en paysage : il tourne sur le serveur de dev de Vite, parce que le vocal (LiveKit) n'est pas simulé et que le test
marque le salon comme rejoint en important le module `voice.svelte.ts` dans la page. `npm run e2e:defilement` (`playwright.defilement.config.ts`,
`e2e/defilement.spec.ts`) défile vite vers le haut dans un salon de 1 500 messages : chaque cran doit déplacer le texte lu d'exactement un cran
(chargement de l'historique, passage en liste fenêtrée, ancrage du navigateur ou tenu par l'app) et l'historique doit arriver avant que la liste bute en haut ; sur un écran de téléphone, il ouvre et ferme aussi le menu par glissement (`src/lib/tiroirtactile.ts`). La CI les lance dans le job `front`.

## Application Windows

Nécessite Rust et, sous Windows, WebView2 (présent sur Windows 11). Configuration figée à la compilation
(modes `windows` et `android`), lue dans `plbls.env` à la racine du dépôt : `API_URL`, `GATEWAY_URL`, **`KEYCLOAK_ISSUER`**, `ENTRACTE_PUBLIC_URL`, `SABLIER_PUBLIC_URL`, `TIRELIRE_PUBLIC_URL`, `GRIFFON_PUBLIC_URL` et `PELLICULE_PUBLIC_URL`
(vide = pas de section Entracte, Tirelire, Griffon ou Pellicule, pas de battement vers Sablier). Une variable `VITE_API_URL`, `VITE_GATEWAY_URL`, `VITE_KEYCLOAK_ISSUER`, `VITE_ENTRACTE_URL`, `VITE_SABLIER_URL`, `VITE_TIRELIRE_URL`, `VITE_GRIFFON_URL` ou `VITE_PELLICULE_URL` de l'environnement l'emporte.

```sh
cd ../../apps/estompe/windows && PATH=../../../node_modules/.bin:$PATH tauri build   # installeur NSIS dans apps/estompe/windows/src-tauri/target/release/bundle/nsis (le CLI Tauri est installé par `npm ci` à la racine du dépôt)
```

Connexion : Authorization Code + PKCE avec le client public `plbls-desktop`, dans le navigateur système ; redirection
`http://127.0.0.1:<port>/callback` (serveur loopback local). Le jeton d'accès reste en mémoire ; le refresh token est dans le
Credential Manager de Windows. Les appels API partent en `Authorization: Bearer`. L'origine de la fenêtre est
`https://tauri.localhost` : à ajouter à `ALLOWED_ORIGINS` du backend. Pas de certificat de signature : SmartScreen avertira
(« Informations complémentaires » → « Exécuter quand même »).

En développement, `just estompe-windows-dev` lance « Estompe Dev » (`tauri dev` avec `tauri.dev.conf.json`, identifiant `fr.plbls.estompe.dev`) :
instance unique, données, WebView2 et Credential Manager séparés, il tourne donc à côté de l'app installée (une connexion à part).

### Build de test isolé de la production

`apps/estompe/windows/src-tauri/tauri.test.conf.json` se fusionne à `tauri.conf.json` (`--config`) : identifiant `fr.plbls.estompe.test`, nom « Estompe Test »,
sans mises à jour (plugin et artefacts désactivés). Il s'installe et tourne **à côté** de l'app de production : dossier d'installation
et de données (`%LOCALAPPDATA%\fr.plbls.estompe.test`), entrées du Credential Manager (le service est l'identifiant de l'app) et
raccourcis sont distincts. Pas de schéma d'URL ni de deep link sur Windows (la connexion passe par le serveur loopback, port choisi
par l'OS). Il reste branché sur les mêmes URL (`plbls.env`) : pour viser un autre backend, exporter `VITE_API_URL`,
`VITE_GATEWAY_URL` et `VITE_KEYCLOAK_ISSUER` avant la commande.

```sh
apps/estompe/windows/scripts/build-test-windows.sh <ticket>   # apps/estompe/windows/src-tauri/target/…/bundle/nsis/Estompe Test_<version>_x64-setup.exe, copié dans apps/estompe/windows/dist-test/
```

Lancer l'installeur (installation par utilisateur), puis « Estompe Test » depuis le menu Démarrer. Désinstaller depuis les
Paramètres Windows ; supprimer `%LOCALAPPDATA%\fr.plbls.estompe.test` pour repartir de zéro. L'origine de la fenêtre
(`https://tauri.localhost`) est celle de l'app de production.

### Mises à jour automatiques

L'app vérifie les mises à jour 15 s après le démarrage puis toutes les 6 h, et propose de les installer (installation passive,
sans assistant). La clé publique et l'adresse (`https://plbls.fr/updates/latest.json`) sont dans `tauri.conf.json` ; la clé
privée est dans `~/.tauri/estompe.key` (hors dépôt, **à sauvegarder** : perdue, plus aucune installation ne peut être mise à jour).

Publier une version : fusionner la PR de livraison, qui pose le tag `estompe-app-vX.Y.Z` (l'API a le sien, `estompe-api-vX.Y.Z` : voir `docs/estompe/AGENTS.md`). Sur cette PR, la CI
(`apps/estompe/windows/ci/construire.sh`) exécute `apps/estompe/windows/scripts/release-windows.sh`, embarque l'installeur signé et `latest.json` dans l'image
`web` (servis sur `/updates/`) : le tag lui donne son numéro, et le déploiement de l'image suffit. Secret du dépôt requis : `TAURI_SIGNING_PRIVATE_KEY`
(contenu de `~/.tauri/estompe.key`). Les apps ne se mettent à jour que si `version` a augmenté : `.version` (racine) monte une fois par livraison, sur la PR de livraison (`scripts/estompe/bump-version.mjs`) : minor +1 si au moins une fusion `feat/…` a touché l'élément depuis la précédente, sinon patch +1 (`release/…` ne compte pas), et au build `bump-version.mjs --apply` recopie `windows` et `android` dans `tauri.conf.json`, `Cargo.toml` et `Cargo.lock`. Voir `docs/estompe/AGENTS.md`. Pour une version majeure, modifier `.version` à la main. L'utilisateur voit un bouton « Mettre à jour » (barre latérale et Paramètres) ; il n'est forcé que si `api/estompe/core/updates.json` le demande au moment de la release (voir « Mises à jour forcées »).

L'app n'installe que des paquets signés par la clé correspondant à la clé publique du build.

### Mesures de performance

Paramètres › Débogage, mode debug activé : « Démarrer une session », puis les scénarios guidés (repos 5 min, gros salon, défilement automatique
10 s, flux de messages, partie de jeu avec overlays, fenêtre réduite), « Arrêter la session » et « Exporter les mesures » (un JSON et un CSV des échantillons).

- Rust (`apps/estompe/windows/src-tauri/src/mesures.rs`) relève chaque seconde la mémoire privée, le working set, son pic et le temps CPU du processus
  hôte et de **tous** les processus WebView2 (liste fournie par `ICoreWebView2Environment13::GetProcessExtendedInfos`, rafraîchie toutes les 5 s).
  Un processus de rendu est attribué à la fenêtre principale ou à un overlay d'après l'adresse de ses cadres (`#overlay`, `#msg-overlay`).
- Le front (`web/estompe/src/lib/sonde.ts`) mesure les intervalles entre images (seulement pendant les scénarios qui en ont besoin), la latence
  réception WebSocket → affichage, la latence de saisie et le démarrage (lancement du processus → première conversation affichée).
- Hors session, rien ne tourne : pas de fil d'échantillonnage, pas d'écouteur, pas de boucle d'images.
- L'export ne contient ni contenu de message ni identifiant ; rien n'est envoyé automatiquement.

Comparer plusieurs exports (médiane des sessions de chaque version et jeu d'options WebView2, scénario par scénario) :

```sh
node apps/estompe/windows/scripts/synthese-mesures.mjs mesures/ --sortie synthese.md
```

### Options de WebView2 (mémoire)

Au démarrage, avant toute webview, `apps/estompe/windows/src-tauri/src/webview2_options.rs` passe à WebView2, par la variable
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (même environnement pour la fenêtre principale et les overlays, sinon WebView2 refuse de les créer) :
`--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,SpareRendererForSitePerProcess,BackForwardCache` (les trois premières sont celles de Tauri par défaut,
réunies en une seule liste car seule la dernière `--disable-features` compte), `--renderer-process-limit=1`, `--disable-site-isolation-trials` et `--js-flags=--optimize-for-size`.
Si un écran est branché sur une carte AMD, `--disable-direct-composition` et `--disable-skia-graphite` s'ajoutent, même options d'économie désactivées. Sans la première, l'image du
curseur se fige en plein écran vidéo alors que le pointeur bouge. La seconde évite que le processus graphique redémarre quand on redimensionne la fenêtre avec la première
(https://github.com/MicrosoftEdge/WebView2Feedback/issues/5865).
Options de l'étude écartées :
- `CalculateNativeWinOcclusion` : sous Windows, c'est elle qui arrête le rendu d'une fenêtre recouverte, par un jeu par exemple ;
- `--disable-extensions` : sans effet, les extensions de WebView2 sont désactivées par défaut ;
- `--disable-component-update` : aucun gain mémoire attendu, et elle peut bloquer la mise à jour de composants du runtime.

Fenêtre principale réduite ou masquée : niveau de mémoire cible bas (`ICoreWebView2_19::MemoryUsageTargetLevel`), rétabli quand elle reprend le focus.
L'interrupteur « Options d'économie de mémoire de WebView2 » (Paramètres › Débogage) écrit `options-webview2` dans `%LOCALAPPDATA%\fr.plbls.estompe` pour
désactiver les options d'économie au prochain démarrage et comparer les mesures. Une variable `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` déjà définie est laissée telle quelle.
Les options actives figurent dans le journal de debug et dans l'export de mesures.

### Overlay natif (expérimental)

Feature cargo `overlay-natif`, désactivée par défaut : overlay des participants du vocal rendu par Slint, avec son moteur logiciel, dans une fenêtre Win32 transparente,
sans webview. Fonctionnement, rendu comparé et mesures restantes : [docs/estompe/overlay-natif.md](../../docs/estompe/overlay-natif.md).

## Application Mac (essai, sans compte Apple)

Même projet Tauri que l'app Windows (`apps/estompe/windows/src-tauri`), complété par `tauri.macos.conf.json` et `Info.plist` ; le front est dans `apps/estompe/macos/src`
(`--mode macos`) et reprend la connexion, les mises à jour, les téléchargements et le raccourci push-to-talk de Windows. L'app est universelle (Apple Silicon et Intel), pour macOS 14 ou plus.
L'origine de sa fenêtre est `tauri://localhost`, à garder dans les variables `*ALLOWED_ORIGINS` de `plbls.env`.

- **Signature** : ad hoc (`signingIdentity: "-"`), gratuite. L'app n'est pas validée par Apple : à la première ouverture, il faut passer par Réglages Système › Confidentialité et sécurité › « Ouvrir quand même ».
- **Après une mise à jour** : macOS ne reconnaît pas la nouvelle version comme la même app. Il peut redemander l'accès au micro et à la caméra, et le mot de passe de session pour lire le trousseau, où est gardé le refresh token.
- **Mises à jour** : même `latest.json` que Windows (`darwin-aarch64` et `darwin-x86_64`, ajoutés par `ajouter-latest.mjs`), même clé de signature. L'app doit être dans Applications, pas ouverte depuis le dmg.
- **Absents** : overlay, clips, IA locale, dictée sur l'appareil, jeu en cours, choix du dossier de téléchargement. Un clic sur une notification n'ouvre pas la conversation. Les statistiques de Sablier comptent l'app comme « web ».

```sh
apps/estompe/macos/scripts/release-macos.sh   # sur un Mac → web/estompe/plateforme/dist-updates/Estompe.dmg
```

Sur la PR de livraison, `apps/estompe/macos/ci/construire.sh` compile l'app, l'installe depuis le dmg, vérifie qu'elle démarre et garde le dmg. La fusion le publie sur `/updates/Estompe.dmg`. Une PR ordinaire ne compile pas l'app Mac.

## Applications Android et iOS (hors stores)

Même code Tauri 2 que l'app Windows, projet Android commité dans `apps/estompe/android/src-tauri/gen/android` (capacités mobiles : `apps/estompe/android/src-tauri/capabilities/mobile.json`). Connexion en PKCE dans le navigateur système ; redirection `fr.plbls.estompe:/callback` (schéma privé, RFC 8252) au lieu du serveur loopback, que le système suspend avec l'app. **Le client Keycloak `plbls-android` (public, PKCE) doit accepter l'URI de redirection `fr.plbls.estompe:/callback`.** La connexion en cours (state, verifier PKCE) est gardée dans le stockage de l'app pendant 10 minutes : si Android recharge la page ou relance l'app pendant que l'utilisateur est dans le navigateur, la page suivante échange le code reçu au lieu de le perdre ; une redirection reçue hors connexion est ignorée, et un échec de l'échange s'affiche sans renvoyer vers Keycloak. Mise à jour intégrée : l'app lit `/updates/android.json` (version et SHA-256 publiés par `release-android.sh`), télécharge l'APK, vérifie sa somme (le natif refuse un APK dont la somme diffère) et ouvre l'installeur Android (permission « installer des applications inconnues » demandée au premier essai) ; la première installation reste manuelle. Session : le refresh token est gardé côté Kotlin (`Session.kt`), chiffré en AES-GCM par une clé du Keystore Android, exclu des sauvegardes (`allowBackup="false"`, `dataExtractionRules`) et jamais renvoyé au front ; l'échange du code, le renouvellement et la déconnexion passent par le canal `window.EstompeSession` (`addWebMessageListener`, injecté dans le seul cadre principal d'origine `https://tauri.localhost`, jamais dans les lecteurs intégrés en iframe), qui ne rend que des jetons d'accès. L'émetteur Keycloak et l'API utilisés par le natif (actions des notifications) sont figés au build (`BuildConfig`, mêmes `VITE_KEYCLOAK_ISSUER` et `VITE_API_URL` que le front : variable d'environnement, sinon `KEYCLOAK_ISSUER` et `API_URL` de `plbls.env`). Sur une WebView sans `addWebMessageListener`, le refresh token reste dans le stockage de la page et les actions des notifications ne sont pas authentifiées.

**Geste retour.** L'app Android écoute le bouton retour (`onBackButtonPress`, `apps/estompe/android/src/retour.ts`) et le confie à `retour()` (`web/estompe/src/lib/retour.ts`) : il ferme d'abord le plein écran, un popover ouvert ou le dernier élément inscrit par `fermableParRetour` (modales `Modal` et `ConfirmModal`, menu contextuel — ces trois-là dans `@plbls/ui-svelte`, dont vient la pile —, tiroir de navigation, marge superposée, profil, paramètres, visionneuse, sélecteurs de smileys et de GIF, mode théâtre, récap), puis revient dans l'historique, puis à l'accueil ; depuis l'accueil sans historique, l'app passe en arrière-plan (`EstompeNative.arrierePlan`, `moveTaskToBack`) au lieu de se fermer. Un nouvel élément qui se ferme par Échap s'inscrit aussi : `$effect(() => fermableParRetour(() => onclose()))`, ou sous condition `$effect(() => { if (ouvert) return fermableParRetour(() => (ouvert = false)) })`.

Sur le site, dans la PWA et sous Windows, la même pile pose une étape d'historique par chose ouverte (`web/estompe/src/lib/historique.ts`) : Retour ferme la dernière, la page ne change que quand plus rien n'est ouvert, et une fermeture par la croix, Échap ou un choix retire son étape. Un changement de page ferme ce qui était ouvert. Le plein écran et les popovers `auto` s'inscrivent seuls. Tout passe par `router` (jamais `history` ni `location.hash`) : `go` ajoute une étape, `remplacer` n'en ajoute pas, `remonter(liste)` revient à la liste d'où l'on vient (attribut `data-retour` sur un lien). Sur Android, `platform.retourNatif` laisse le bouton système décider seul.

**Garder sa place.** `use:garderPlace` (`web/estompe/src/lib/place.svelte.ts`) sur le cadre qui défile rend la hauteur de chaque adresse, au retour comme après un rechargement. Le filtre, l'onglet, la période et le mot cherché vivent dans l'adresse (`router.parametre('q')`, `router.regler({ q })`), une fiche s'ouvre par `router.ouvrirFiche` et se ferme par `router.fermerFiche`. Une conversation revient au premier message visible (`lectures`). L'espace IA garde tout en mémoire et l'oublie au verrouillage.

**Ouvrir et partager une photo.** L'app Android se déclare pour `image/*` dans « Ouvrir avec » (`VIEW`) et « Partager » (`SEND`, `SEND_MULTIPLE`). `Recues.kt` garde les adresses reçues (`content://` seulement, jamais celles des fournisseurs de Plbls), les copie dans le cache quand la page les demande et les rend par morceaux sur le canal `window.EstompeSession` (opérations `recues` et `recueLire`). `platform.photosRecues` les donne à `PhotosRecues.svelte`, qui affiche la photo, puis la joint au brouillon d'une conversation (`app.fichiersAJoindre`, lu par `Composer`) ou l'importe dans Pellicule.

**Android (APK).** Prérequis : JDK 17, SDK Android + NDK 26, `rustup target add aarch64-linux-android`. Créer une fois la clé de signature, **à sauvegarder** (Android refuse de mettre à jour un APK signé avec une autre clé) :

```sh
keytool -genkeypair -keystore ~/.android/estompe.jks -alias estompe -keyalg RSA -keysize 2048 -validity 10000
ANDROID_KEYSTORE_PASSWORD=… apps/estompe/android/scripts/release-android.sh   # → web/estompe/plateforme/dist-updates/Estompe.apk
```

CI : définir la variable de dépôt `ANDROID_APK=1` et les secrets `ANDROID_KEYSTORE_B64` (`base64 -w0 estompe.jks`) et `ANDROID_KEYSTORE_PASSWORD` ; l'APK est servi sur `/updates/Estompe.apk` (boutons « Télécharger » de la connexion et des Paramètres). Installation : autoriser les sources inconnues sur le téléphone. arm64 uniquement (téléphones récents).

**Push (app fermée) via FCM.** Créer un projet Firebase (gratuit), y ajouter l'app Android `fr.plbls.estompe`, puis :
1. télécharger `google-services.json` dans `apps/estompe/android/src-tauri/gen/android/app/` (ignoré par git ; en CI : secret `GOOGLE_SERVICES_JSON_B64`, `base64 -w0 google-services.json`). Sans lui l'APK se construit, sans push ;
2. générer une clé de compte de service (Paramètres du projet › Comptes de service) et mettre son JSON encodé (`base64 -w0 cle.json`) dans `FCM_SERVICE_ACCOUNT`, variable commune à Estompe et Entracte (`deploy/.env.example`, `secret/commun` de Vault).

Activation : Paramètres › « Notifications push ». Le serveur envoie alors les mentions et messages privés aux destinataires hors ligne ; Google voit le titre et le texte du message passer par FCM.

**iOS.** Non automatisé : il faut un Mac (Xcode) et Apple n'autorise l'installation hors App Store que via un compte gratuit (app valable 7 jours, à re-signer avec AltStore/Sideloadly) ou payant. Sans cela, la PWA reste l'option : Safari › Partager › « Sur l'écran d'accueil ». Pour tenter l'app native sur un Mac : `npm run tauri ios init`, puis `npm run tauri ios build` et signer l'IPA.

## Mises à jour forcées

`api/estompe/core/updates.json` (embarqué par l'API, lu par la CI via `scripts/estompe/update-policy.mjs`) : `mandatory` (la dernière release s'impose), `minVersion` (tout client en dessous doit se mettre à jour, même après plusieurs releases sautées) et `message` (raison affichée), communs, surchargeables dans `platforms.web|android|windows`. La CI les écrit dans `latest.json` (Windows), `android.json` et `web.json` (web et PWA) ; `force` reprend `mandatory` pour les anciens clients, qui ignorent les autres champs. L'app relit le JSON au démarrage, au retour au premier plan et toutes les 30 minutes (`lib/updater.svelte.ts`) : sans forçage, bandeau « Nouvelle version disponible » (« Plus tard » possible) ; avec forçage, écran bloquant « Mise à jour requise » (`ForcedUpdate.svelte`), après 2 minutes de compte à rebours si l'utilisateur est en vocal ou écrit (brouillons déjà enregistrés par le composeur ; le web se recharge alors tout seul). L'API refuse (426) les clients sous `minVersion`, ce qui couvre ceux qui n'ont pas relu le JSON. Remettre `mandatory` à `false` et `minVersion` à `""` une fois la migration terminée (les versions des clients connectés sont dans les journaux de l'API et le tableau de bord d'administration).
