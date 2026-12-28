# CI / CD (GitHub Actions)

La CI est commune au monorepo (`.github/workflows/` à la racine). Runners GitHub (`ubuntu-latest`, `macos-latest` pour l'app Mac).

1. **PR ordinaire** : l'essentiel, en parallèle, sans construire d'image ni d'app.
2. **PR de version** (`ci/version`) : tous les contrôles sur l'ensemble de ce qui part, puis les images et les apps, construites et essayées une seule fois.
3. **Tag** : les images et les apps de la PR de version reçoivent leur numéro, sans être reconstruites.

| Workflow | Quand | Rôle |
|---|---|---|
| `ci.yml` | toute PR (un push annule le run précédent), et appelé en entier par `livraison.yml` pour la PR de version | contrôles de ce que la PR touche, puis job final `ci` |
| `pr-conventions.yml` | toute PR, et à chaque modification de sa description | nom de branche et description (`scripts/ci-conventions-pr.mjs`) |
| `livraison.yml` | push sur `main` et `ci/version`, tags `<composant>-vX.Y.Z`, lancement manuel | `main` : PR de version, tags, caches ; `ci/version` : contrôles complets et candidats ; tag : publication |
| `estompe-beta.yml` | lancement manuel sur la branche d'une PR | check, tests et build du front de la PR, puis image `ghcr.io/plblsfr/web:beta` (et `beta-pr<n>`, `beta-<sha>`) ; ni `latest`, ni tag, ni release |
| `packages-cleanup.yml` | chaque dimanche, ou à la main | nettoyage des images de `ghcr.io/plblsfr/*` |
| `_image.yml`, `_app.yml`, `_virage.yml` | appelés par les autres | une image Docker ; l'image `web` avec les apps Windows, Mac et Android d'Estompe ; l'AAB et l'APK de Virage |

Contrôles obligatoires du ruleset `main` (`scripts/configurer-github.sh`) : `ci` et `conventions`. Sur la PR de version, le contrôle `ci`
vient de `livraison.yml` (push sur `ci/version`) ; celui de `ci.yml` s'y nomme `ci (pull request)` et ne compte pas.

## Ce qui est lancé (`scripts/ci-plan.mjs`)

Les workflows n'ont pas de filtre `paths` (un contrôle obligatoire jamais créé bloquerait la PR). Le job `plan` appelle `ci-plan.mjs`, qui
rend un JSON lu par les conditions et les matrices des autres jobs. Chemins en syntaxe glob de git, préfixe `!` pour exclure.

- `pr` : compare le commit de fusion à son premier parent. Modifier `ci.yml` ou `ci-plan.mjs` lance tous les contrôles. Un `*.md` seul ne lance que `front` (lint et liens) et `changelog`.
- `complet` : tout, pour la PR de version.
- `livraison` : sur `ci/version`, les éléments dont la version de `.version` n'a pas encore de tag ; sur un tag, son composant (refusé si sa version n'est pas celle de `.version`).

Le script décrit aussi chaque image (Dockerfile et chemins dont elle dépend) et chaque composant. Test : `scripts/ci-plan.test.mjs`.

## `ci.yml` (PR)

- `changelog` : exige un nouveau `changelog.d/*.md` si un dossier d'Estompe change ; exempté pour `ci/`, `docs/`, `release/` et Dependabot.
- `front` : version de Node, copies de `@plbls/ui`, tests des scripts communs, liens Markdown, `just lint`, `npm audit` d'Estompe, puis `check`, `test` et `build` de chaque espace npm touché.
- `front-e2e` : sections de l'app selon les permissions (API simulées), réparties sur trois jobs, et la page d'état de Vigie.
- `rust-lint` : une fois pour tout le workspace : version de Rust des Dockerfiles, fmt, clippy, règle « le cœur d'Estompe ne dépend d'aucun bloc », `cargo deny`.
- `rust-test` : jusqu'à trois jobs, `estompe`, `services` (et `commun`) et `entracte-sablier`, avec seulement les services touchés.
  PostgreSQL 17 (sans écriture synchrone sur le disque : la base est jetable) et Redis à côté du runner, une base par test ; ffmpeg et exiftool installés par apt.
- `estompe-e2e` : messagerie et vocal de bout en bout avec la vraie API, PostgreSQL, LiveKit et Chromium.
- `estompe-tauri` : `scripts/estompe/tests-tauri.sh` : tests de l'app Windows (dont `overlay-natif` et `instant-replay`) et du crate commun, `cargo check` de l'app Android hors Android et de l'app Windows pour `x86_64-pc-windows-gnu`.
- `virage-android` : lint, tests unitaires et compilation des tests sur appareil.
- `images` : seulement les images dont le Dockerfile a changé (toutes si `_image.yml` ou `ci-essai-image.sh` change), construites et essayées sans être publiées.
- `ci` : toujours créé ; échoue si un job a échoué ou a été annulé (un job ignoré compte comme réussi).

Une PR ne construit donc ni les images, ni les apps Mac, Windows et Android signées : une erreur propre à ces builds apparaît sur la PR de version.

## La PR de version (push sur `ci/version`)

Chaque fusion dans `main` met à jour `ci/version` et relance `livraison.yml` sur cette branche (le run précédent est annulé) :

- `version-seule` : échoue si un autre fichier que `.version`, les manifestes des services (`bump-version.mjs --fichiers`) et `CHANGELOG.md` change (hors suppression
  d'entrées de `changelog.d/`), si `CHANGELOG.md` perd une ligne, si `.version` n'a pas exactement les éléments attendus au format `x.y.z`, ou si un manifeste ne reprend pas sa version.
- `controles` : `ci.yml` en entier, sur tout ce qui part ensemble.
- `images`, `app`, `virage` : construisent un **candidat** par élément à livrer. Son nom, `candidat-<empreinte>`, est calculé d'après le contenu des
  fichiers dont il dépend : s'il existe déjà, rien n'est reconstruit. Il n'est publié qu'après son essai : démarrage de l'image avec
  `deploy/<projet>/.env.example` et un PostgreSQL, migrations, `/readyz` (`scripts/ci-essai-image.sh`) ; installeur, dmg installé et démarré, APK servis par l'image `web` ; Virage dans un émulateur.
- `ci` : le contrôle obligatoire de cette PR.

L'AAB et l'APK de Virage sont un artefact GitHub (90 jours), les autres candidats des images de `ghcr.io` (gardées 30 jours par `packages-cleanup.yml`).

## Les tags

La fusion de la PR de version pose les tags (job `tags`). Sur un tag, `livraison.yml` recalcule l'empreinte et retrouve le candidat : l'image reçoit
`X.Y.Z` et `latest`, l'artefact de Virage est repris sous `virage-X.Y.Z`. Si le candidat manque (nettoyé, tag posé à la main, sources différentes), il est construit et essayé à ce moment-là.
`release` crée la release GitHub des services et de `ui` (avec les archives de `packages/ui/dist`) ; Estompe et Virage n'en ont pas.

## Sur `main`

- `estompe-version` : à chaque fusion, recalcule `.version` d'après toutes les fusions depuis le dernier commit de `main` qui a modifié `.version` (une montée par élément :
  minor si une fusion `feat/` l'a touché, sinon patch ; nom de branche lu dans le message du commit de fusion, voir `docs/estompe/AGENTS.md`), recopie la version des services
  dans leurs manifestes, pousse le tout sur la branche unique `ci/version` et ouvre ou met à jour la PR « chore(version) » (secret `CI_PAT` : avec `GITHUB_TOKEN`, aucun workflow ne partirait).
  Pour mettre à jour `ci/version`, il y fusionne `main` en reprenant tout l'arbre de `main` (`git read-tree --reset`) puis ses fichiers de version : un conflit ne le bloque pas.
  Ne fusionner cette PR qu'au moment de livrer. Relancé, il ne fait rien de plus. Ignoré si le message du commit contient `[skip ci]`.
- `tags` (`scripts/ci-tags.sh`) : cherche la dernière fusion de `ci/version` et pose sur ce commit le tag annoté de chaque version qui n'en a pas encore, un par un.
  Aucun tag existant n'est touché ; un run annulé ou en échec est rattrapé par la fusion suivante ou un lancement manuel sur `main`.
  Pousse avec `CI_PAT`, le jeton d'un admin : le ruleset `tags de livraison` leur réserve la création.
- `estompe-ffmpeg-miroir` : copie l'archive ffmpeg épinglée dans `apps/estompe/windows/scripts/ffmpeg.json` (autobuild BtbN, purgé en amont au bout d'une
  quinzaine de jours) dans la pré-release `ffmpeg-<tag>` du dépôt (`scripts/estompe/ffmpeg-miroir.sh`, somme SHA-256 vérifiée), d'où `fetch-ffmpeg.mjs` la
  télécharge en premier. Pour changer de ffmpeg, épingler un autobuild encore publié chez BtbN : le miroir est posé à la fusion.
- `estompe-ci-image` : image de job `ghcr.io/plblsfr/estompe-ci`, si `deploy/estompe/ci/` a changé ; incrémenter `:4` dans `livraison.yml`, `deploy/estompe/ci/Dockerfile` et `_app.yml`.
- `cache-rust`, `cache-npm` : écrivent les caches lus par les PR.

`main` ne publie aucune image : le tag `:edge` n'est plus mis à jour.

## Droits et environnements

- Chaque workflow a `permissions: contents: read` en tête ; un job ne reçoit d'écriture que s'il publie. Un workflow appelé ne peut que réduire les droits de l'appelant.
- `actions/checkout` avec `persist-credentials: false` partout, sauf `estompe-version` et `tags`, qui poussent `ci/version` et les tags de livraison avec `CI_PAT`.
- Les valeurs venues d'entrées, de sorties ou de secrets passent par `env:` et sont lues `"$VAR"` dans les scripts, jamais interpolées
  `${{ … }}` dans un `run:`.
- Connexion à ghcr.io : secret `PACKAGES_PAT`, jamais au niveau du dépôt (un `workflow_dispatch` lancé depuis n'importe quelle
  branche y aurait accès), mais dans un environnement :

| Environnement | Branches | Jobs | `PACKAGES_PAT` |
|---|---|---|---|
| `packages` | `main`, `ci/version`, tags `*-v*` | `_image.yml` hors PR, `candidat`, `image` et `version` de `_app.yml`, `estompe-ci-image`, `packages-cleanup.yml` | `write:packages` et `delete:packages` |
| `beta` | toutes, chaque lancement approuvé par le propriétaire | `image` d'`estompe-beta.yml` | jeton distinct, `write:packages` seulement |
| `livraison` | `main`, `ci/version`, tags `*-v*` | `windows`, `macos` et `android` de `_app.yml`, `android` de `_virage.yml` | `read:packages` (avec les secrets de signature) |

`ci/version` a accès à ces secrets : cette branche ne contient que du code déjà fusionné dans `main` et des numéros de version.

`scripts/configurer-github.sh` crée les trois environnements et leurs règles de branche (et le relecteur de `beta`). Reste à la main
(Settings › Environments) : y créer les secrets `PACKAGES_PAT`, puis supprimer le secret `PACKAGES_PAT` du dépôt (Settings › Secrets and
variables › Actions). Jetons : un jeton fine-grained limité aux paquets utiles quand GitHub le permet pour ghcr.io, sinon un PAT classique
du propriétaire des paquets, un par environnement avec les seules portées du tableau. Sans `PACKAGES_PAT`, `_image.yml` ne
peut pas publier ; les autres jobs se rabattent sur `GITHUB_TOKEN`, qui n'écrit que dans les paquets dont l'accès Actions inclut
`plbls.fr` en écriture : les paquets créés par les anciens dépôts le refusent (`denied: permission_denied: read_package`).

## Caches

- Une PR ne lit que les caches de sa branche et de `main` : les caches partagés sont donc écrits sur `main` par `livraison.yml`, et seulement
  quand leur clé n'existe pas encore (recherche `lookup-only`, quelques secondes sinon).
- Cargo : trois caches écrits sur `main`, `rust-lint-v2-` (clippy), `rust-test-v2-` (tests, et API de `estompe-e2e`) et `tauri-test-v2-` (apps Tauri), clé sur les `Cargo.lock`
  et `rust-toolchain.toml`, repli sur le préfixe. `CARGO_INCREMENTAL=0` et sans infos de débogage pour réduire la taille. `cargo-deny` a son propre cache par version.
- Apps signées : `tauri-win-`, `tauri-mac-release-` et `android-`, écrits sur `ci/version` et réutilisés d'une mise à jour de la PR de version à l'autre.
- npm : `actions/setup-node` avec `node-version-file: .nvmrc` et `cache: npm` (un seul `package-lock.json`).
- Docker : `:buildcache` de chaque image dans le registre, lu et écrit par la PR de version et les tags. Le `Dockerfile` Rust compile les
  dépendances dans leur couche (`cargo-chef`). Les paquets sont privés : une PR qui change un Dockerfile construit son image sans cache.
- `Swatinem/rust-cache` non retenu : action tierce de plus à autoriser (`patterns_allowed` de `scripts/configurer-github.sh`) pour un gain
  faible ; `actions/cache` suffit avec des clés communes.

## Ajouter un projet

- Service Rust : son nom dans `SERVICES_RUST` de `scripts/estompe/version.mjs`, d'où viennent son image, ses tests et sa version. Compléter `version-seule` (`livraison.yml`), `PACKAGES` (`packages-cleanup.yml`)
  et, si le démarrage demande une variable de plus, `scripts/ci-essai-image.sh`.
- Projet npm : une ligne dans `espaces` de `scripts/ci-plan.mjs`.
- Autre : un booléen dans `ci-plan.mjs` et un job dans `ci.yml`, ajouté aux `needs` de `ci`. Le ruleset ne change pas.

## Version beta d'une PR (`estompe-beta.yml`)

Pour essayer le front d'une PR branché sur la prod sans l'imposer à tout le monde. Actions → `estompe-beta` → « Run workflow »
sur la branche de la PR (menu « Use workflow from » ; le workflow refuse `main` et les tags), avec le numéro de la PR pour nommer le tag `beta-pr<n>`.
La publication (job `image`, environnement `beta`) attend l'approbation du propriétaire du dépôt : elle exécute le build du code de la PR avec `PACKAGES_PAT`.
Le workflow ne récupère jamais le code d'une autre référence que celle où il tourne : le code de la PR ne s'exécute pas avec les droits de `main`. Le workflow lance `check`, les tests et le build du front de la PR,
puis publie `ghcr.io/plblsfr/web:beta` (dernière beta), `beta-pr<n>` et `beta-<sha>`. Il ne touche ni `latest`, ni les tags,
ni les releases, ni les apps Windows et Android. `packages-cleanup.yml` garde `beta` et supprime les autres tags beta chaque semaine.

Côté infra : un service à côté de `web`, avec l'image `ghcr.io/plblsfr/web:beta` et les mêmes variables
(`API_URL`, `GATEWAY_URL`, `VOICE_URL`), port 8080, sur un sous-domaine de `plbls.fr` (le cookie de session est posé sur `.plbls.fr`), par
exemple `beta.plbls.fr`. Ajouter cette origine à `ALLOWED_ORIGINS` de l'API, et à la liste des adresses de retour du gateway
si elle est restreinte. Redémarrer le service après chaque publication pour qu'il prenne la nouvelle image. La beta travaille sur les
données de prod : seul le front change, l'API reste celle de la prod, donc une PR qui modifie l'API ne se teste pas ainsi.
