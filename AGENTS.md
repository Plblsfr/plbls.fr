# AGENTS.md

Monorepo plbls.fr (détail dans `README.md`) : `api/<projet>` (API Rust), `web/<projet>` (fronts servis dans les navigateurs), `apps/` (apps natives),
`docs/<projet>`, `deploy/<projet>`, `scripts/<projet>` (outillage commun directement dans `scripts/`), `packages/` (libs partagées), `.github/workflows/` (CI).
Un fichier va dans le dossier de son rôle, jamais dans celui d'un autre projet : par exemple un `.env.example` dans `deploy/<projet>/`, pas à côté du code.
Déploiement : un compose de dev pour tout le dépôt, `deploy/docker-compose.dev.yml` (dépendances de dev, variables dans `deploy/dev.env`) et
`deploy/<projet>/docker-compose.<service>.yml` (production, un compose autonome par service, sur le réseau externe `plbls-net` : chaque service ne reçoit que ses variables, tirées du `.env` écrit au déploiement depuis les variables de sa ressource, secrets résolus depuis Vault : listées par leur nom dans `environment:` pour les backends Rust, interpolées `${VAR}` pour les autres, jamais de valeur écrite dans le compose ; un nom de variable n'appartient qu'à un projet, sauf les communes de `deploy/.env.example`) ; voir `deploy/README.md`.
L'infrastructure (Keycloak, PostgreSQL, stack média) est dans le dépôt privé `plbls.fr-infra`.

## Adresses et réglages
- **Rien de propre au déploiement en dur dans le code** : ni domaine, ni URL, ni adresse d'un service interne, ni e-mail de Plbls. La valeur est dans `plbls.env`
  (ou l'environnement du conteneur, qui l'emporte ; `deploy/dev.env` en dev ; Vault pour un secret) et le code la lit par sa variable.
- **Pas de valeur de secours, pour une adresse comme pour un réglage** (limite, durée, chemin, modèle…) : si la variable manque ou est invalide, le service refuse de démarrer et la nomme (`commun::env::requise`, `nombre`, `entier_requis`, `url_requise`, `url_gateway`, `origines`).
  Un nouveau réglage s'écrit dans `plbls.env` et dans `deploy/dev.env`. Restent dans le code les constantes qu'on ne règle pas : format, algorithme, affichage, protection technique.
- Toute variable a sa fiche dans `variables.toml` (rôle, services qui la lisent, `secret`, `facultative`, `externe`, `perte`, `si_changee`, `rotation_jours`), jamais sa valeur ; vérifié par `scripts/check-variables.mjs`.
- Une adresse a une seule variable, partagée par tous ceux qui la lisent (`GATEWAY_URL`, `WEB_PUBLIC_URL`, `<X>_PUBLIC_URL`, `DOMAINE`). Dans un exemple ou un test : `exemple.fr`.
- Une app installée (Tauri, Android) lit `plbls.env` à la construction : jamais une adresse recopiée dans son code.
- Contrôle : `scripts/check-adresses.mjs` (`npm run lint`, et le job `plan` de chaque PR, quels que soient les fichiers touchés) refuse le domaine de `plbls.env`, les adresses `http://<service>:<port>` et, dans `api/`, une valeur de secours à côté du nom d'une variable. Une exception s'ajoute dans ce script, avec sa raison.

## Appels entre services
- **Appel direct** : une appli ou un service appelle directement le service propriétaire de la donnée ou de l'action, jamais un autre service qui ne ferait que transmettre.
  Pour changer des droits, Tanière appelle aegis, pas Estompe.
- Besoin d'une information d'un autre service en plus : la lui demander, puis faire soi-même l'appel au propriétaire (Tanière lit un pseudo chez Estompe, puis appelle aegis).
- Une route qui n'a qu'un seul service appelant et n'utilise aucune donnée du service qui la porte va chez cet appelant. Une route relais sans appelant se supprime.
- Ne sont pas des détours : la passerelle `security`, qui authentifie et route le trafic public ; un backend qui relaie pour sa propre interface vers le propriétaire ;
  un service qui en appelle un autre pour son propre travail (vérifier un droit chez aegis avant d'agir).
- Avant d'ajouter un appel ou une route : chercher qui possède la donnée, et qui appelle déjà la route.

## Git
- **Ne jamais ajouter de ligne `Co-Authored-By: Claude …` dans les messages de commit.**
- Ne pas ajouter non plus de mention « Generated with Claude Code » dans les commits.
- Ne jamais forcer un push ; ne pas pousser directement sur `develop` ni sur `main`, passer par une PR.
- Toute branche part de `develop` et sa PR vise `develop`. `main` n'accepte que la PR de livraison, de `develop` vers `main`.
- Tags de livraison : `<composant>-vX.Y.Z` (`security`, `aegis`, `entracte`, `sablier`, `regie`, `tirelire`, `griffon`, `escale`, `pellicule`, `vigie`, `grenier`, `sentinelle`, `taniere`, `ui`, `estompe-api`, `estompe-app`, `virage` ; `keycloak` dans `plbls.fr-infra`).

## Release
- « Fais une release » : suivre `agents/skills/estompe-release/SKILL.md` (PR de `develop` vers `main`, description écrite et vérifiée par la CI : changelog, note de version en JSON, consignes de déploiement).
- Toute PR qui demande une action au déploiement la déclare dans `## Déploiement` de son fichier `changelog.d/` ([format](changelog.d/README.md)), jamais seulement dans la conversation.

## CI
- Un seul workflow de PR, `ci.yml`, sans filtre `paths` : `plan` (`scripts/ci-plan.mjs`, un JSON de ce que la PR touche), puis des jobs conditionnés à ce plan
  (`front`, `front-e2e`, `rust-lint` une fois pour tout le workspace, `rust-test`, `e2e`, `natif` : un job par app et par plateforme), et le job final `ci`, contrôle obligatoire.
  Une PR ne construit une image que si son Dockerfile change. Nouveau service Rust : `SERVICES_RUST` de `scripts/estompe/version.mjs` (voir « Ajouter un projet » de `docs/estompe/ci.md`).
- App native : `apps/<projet>/<android|windows|linux|macos>/ci/` avec `verifier.sh` (PR), `construire.sh` (livraison) et, au besoin, `essayer.sh`. Aucun nom de projet dans les workflows.
- `livraison.yml` : sur `develop`, quand la PR de livraison est ouverte, monte les versions, lance tous les contrôles et construit une seule fois les images et les apps (`_image.yml`, `_natif.yml`) ;
  sur `main`, leur donne leur numéro sans les reconstruire, pose les tags et crée une seule release GitHub `livraison-AAAA.MM.JJ`.
  `estompe-beta.yml` (lancement manuel) publie le front d'une PR en image `web:beta`, sans tag ni release.
- Contrôles obligatoires des rulesets `develop` et `main` (`scripts/configurer-github.sh`) : `ci` et `conventions`.
- Toute PR : branche `<type>/<slug-court>` (`feat`, `fix`, `chore`, `docs`, `ci`) ou `release/…`, et une description ; vérifié par `pr-conventions.yml`.
- Actions épinglées par SHA complet (`uses: owner/action@<sha> # vX.Y.Z` ; `# stable` pour `dtolnay/rust-toolchain`, qui ne publie pas de tag `vX.Y.Z` : une branche par toolchain) ; `permissions: contents: read` en tête, droits d'écriture au seul job qui publie.
- Détail (déclencheurs, caches, jobs) : `docs/estompe/ci.md`.

## Rust
- Workspace Cargo unique à la racine (`Cargo.toml`) : membres `api/commun` (code partagé : en-têtes d'identité signés, jetons de service, client HTTP sans redirection, manifeste aegis, échappement `LIKE`, format et émission des évènements de statistiques), `api/security`, `api/aegis`, `api/entracte`, `api/sablier`, `api/regie`, `api/tirelire`, `api/griffon`, `api/escale`, `api/pellicule`, `api/vigie`, `api/grenier`, `api/sentinelle`, `api/taniere`, `api/estompe/*`.
  Un seul `Cargo.lock`, un seul `rust-toolchain.toml` (version aussi dans les `FROM rust:` des Dockerfiles, vérifiée par la CI), un seul `deny.toml`.
- Versions et features communes dans `[workspace.dependencies]` ; un membre écrit `dep.workspace = true` (features en plus si besoin) et `[lints] workspace = true`.
- Nouveau backend : `api/<nom>`, ajouté à `members`. `.dockerignore` racine et le `Dockerfile.dockerignore` d'aegis envoient déjà tout `api/` ; ajouter son nom à
  `SERVICES_RUST` de `scripts/estompe/version.mjs`, d'où viennent ses tests, son image et sa version.
- Exception : les apps Tauri d'Estompe (`apps/estompe/{crates/core,windows,android}`) restent hors du workspace, avec leur `Cargo.lock` et la toolchain stable.
- Contrôles : `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo deny check`.

Chaque projet peut avoir son propre `AGENTS.md` dans `docs/<projet>/` (par exemple `docs/estompe/AGENTS.md`) : il complète celui-ci pour tous les dossiers du projet.
Il n'est pas chargé automatiquement : avant de toucher à un dossier d'Estompe (`*/estompe/`, `.version`, `changelog.d/`, `agents/skills/`), lire `docs/estompe/AGENTS.md`.

## Qualité du code non Rust (lint, types, tests)
Mêmes commandes en local et en CI (job `front` de `ci.yml`, lint lancé selon les chemins touchés) : `just lint`, `just check`, `just test`. Le `justfile` racine est le seul
point d'entrée de l'outillage (pas de Makefile par projet) : une commande de dev d'un projet y devient une recette `<projet>-…`.
- **Format** : `.editorconfig` à la racine (UTF-8, LF, 2 espaces ; 4 pour Rust et Python).
  Le formateur de Biome n'est pas imposé : le code existant est mis en forme à la main, en lignes denses, et le formater réécrirait
  des dizaines de milliers de lignes. Pour l'imposer à un dossier, l'activer dans `overrides` de `biome.json`.
- **JS, TS, CSS, JSON** : Biome (version épinglée dans le `package.json` racine, config `biome.json`), règles recommandées moins celles
  qui contredisent le style du dépôt (`!`, `any`, `!important`…). `npm run lint` à la racine vérifie tout le dépôt. Exclus : copies de
  `@plbls/ui` (`vendor/plbls-ui`), fichiers générés ou tiers (`src-tauri/gen`, mediapipe). La même commande refuse une taille de texte sous 12 px
  (`scripts/check-tailles.mjs`) : écrire `var(--t-min)`.
- **Interface** : ne jamais recréer un élément (bouton, champ, segment, alerte, état vide, modale, carte…) sans avoir vérifié s'il existe dans
  `@plbls/ui-svelte` ([`COMPOSANTS.md`](packages/ui-svelte/COMPOSANTS.md), composants puis classes CSS). S'il existe presque, regarder d'abord si une
  variante, une prop ou un contenu l'adapte au besoin, et l'étendre. N'en créer un que si rien ne convient ; générique (aucun état ni appel
  d'API d'une app), il va dans la lib avec son test, sa fiche et sa démo (règles dans son [`README.md`](packages/ui-svelte/README.md)).
  Un élément fait deux fois mérite d'être unifié dans les composants : pas de deuxième copie ; à défaut, une ligne dans
  [`DOUBLONS.md`](packages/ui-svelte/DOUBLONS.md), retirée quand il est migré.
- **Svelte** : `svelte-check` (`npm run check` du projet). **Types** : chaque frontal étend `tsconfig.base.json` (strict, ES2022).
- **Tests unitaires** : vitest dans chaque frontal et dans `packages/ui` (`src/**/*.test.ts` ou à côté du fichier testé) ;
  **e2e** : Playwright dans le projet testé (`<frontal>/e2e/*.spec.ts`, `playwright.config.ts`, `npm run e2e`).
- **Scripts shell** : `#!/usr/bin/env bash` puis `set -euo pipefail` ; `#!/bin/sh` puis `set -eu` seulement pour ce qui tourne dans
  une image Alpine ou nginx. `shellcheck` doit passer (`scripts/lint-shell.sh` vérifie aussi le shebang et la ligne `set`).
- **Documentation** : décrit l'état actuel (l'historique est dans git, pas de document de migration terminé). Les liens Markdown internes
  sont vérifiés par `scripts/check-links.mjs` (`just lint` ; en PR, job `front` de `ci.yml` dès qu'un `.md` change) ; `CHANGELOG.md`, `changelog.d/` et les copies `vendor/` sont exclus.
- **Autres scripts** : bash pour l'orchestration, `.mjs` quand le projet est déjà en Node. Pas de nouveau script Python.
- **Python (décision)** : les scripts Python existants (tests de bout en bout de `security`)
  sont gardés : stdlib seulement, aucune dépendance, ils marchent. Le code commun (HTTP sans redirection, appels JSON, vérifications)
  est dans `scripts/python/devcommun.py`, importé par `scripts/security/devlib.py`. Ils sont vérifiés par `ruff` (config `ruff.toml`,
  version épinglée dans `.github/workflows/ci.yml`). Un script réécrit passe en `.mjs` ou en test Rust du projet.
