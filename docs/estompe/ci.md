# CI / CD (GitHub Actions)

La CI est commune au monorepo (`.github/workflows/` à la racine). Runners GitHub (`ubuntu-latest`, `macos-15-intel` pour les apps Mac, les machines Mac arm64 manquant trop souvent).

1. **PR vers `develop`** : l'essentiel, en parallèle, sans construire d'image ni d'app.
2. **PR de livraison**, de `develop` vers `main` : versions et changelog, tous les contrôles sur l'ensemble de ce qui part, puis les images et les apps, construites et essayées une seule fois.
3. **Fusion dans `main`** : les images reçoivent leur numéro sans être reconstruites, puis les tags et une seule release GitHub.

| Workflow | Quand | Rôle |
|---|---|---|
| `ci.yml` | toute PR vers `develop` (un push annule le run précédent), et appelé en entier par `livraison.yml` | contrôles de ce que la PR touche, puis job final `ci` |
| `pr-conventions.yml` | toute PR, et à chaque modification de sa description | branche de départ, branche visée et description (`scripts/ci-conventions-pr.mjs` ; sur la PR de livraison, ses trois parties) ; à l'ouverture de la PR de livraison, lance `livraison.yml` sur `develop` |
| `livraison.yml` | push sur `develop` et `main`, lancement manuel | `develop` : rien sans PR de livraison ouverte, sinon versions, contrôles et candidats ; `main` : publication |
| `entretien.yml` | push sur `develop`, lancement manuel | caches lus par les PR, image de job, miroir de ffmpeg |
| `estompe-beta.yml` | lancement manuel sur la branche d'une PR | check, tests et build du front de la PR, puis image `ghcr.io/plblsfr/web:beta` (et `beta-pr<n>`, `beta-<sha>`) ; ni `latest`, ni tag, ni release |
| `sentinelle-analyse.yml` | chaque matin, ou à la main | failles connues des dépendances et des images, envoyées à Sentinelle ([`docs/sentinelle`](../sentinelle/README.md)) |
| `packages-cleanup.yml` | après chaque livraison, chaque dimanche, ou à la main | nettoyage des images de `ghcr.io/plblsfr/*` |
| `_image.yml`, `_natif.yml` | appelés par les autres | une image Docker ; une app native sur sa plateforme |

Contrôles obligatoires des rulesets `develop` et `main` (`scripts/configurer-github.sh`) : `ci` et `conventions`. Sur la PR de livraison, le contrôle `ci`
vient de `livraison.yml` (sur le dernier commit de `develop`) ; celui de `ci.yml` s'y nomme `ci (pull request)` et ne compte pas.

## Ce qui est lancé (`scripts/ci-plan.mjs`)

Les workflows n'ont pas de filtre `paths` (un contrôle obligatoire jamais créé bloquerait la PR). Le job `plan` appelle `ci-plan.mjs`, qui
rend un JSON lu par les conditions et les matrices des autres jobs. Chemins en syntaxe glob de git, préfixe `!` pour exclure.

- `pr` : compare le commit de fusion à son premier parent. Modifier `ci.yml` ou `ci-plan.mjs` lance tous les contrôles. Un `*.md` seul ne lance que `front` (lint et liens) et `changelog`.
- `complet` : tout, pour la PR de livraison.
- `preparer` (sur `develop`) : les éléments dont la version de `.version` n'a pas encore de tag, sans les apps déjà construites.
- `publier` (sur `main`) : les mêmes, avec leur version ; relancé après la pose des tags, il rend la même chose.

Le script décrit aussi chaque image (Dockerfile et chemins dont elle dépend), chaque app native et chaque composant. Test : `scripts/ci-plan.test.mjs`.

## Apps natives, par plateforme

Les workflows ne connaissent aucun projet : ils préparent la plateforme (`android` : JDK et SDK ; `windows`, `linux`, `macos` : Node et Rust), puis lancent un script du dossier
`apps/<projet>/<plateforme>/ci/`, trouvé par sa seule présence :

| Script | Quand | Rôle |
|---|---|---|
| `verifier.sh` | PR qui touche l'app, PR de livraison | tests, lint, compilation sans signature |
| `construire.sh` | PR de livraison, si la version de l'app monte | app signée ; dépose ses fichiers dans `sortie/` (racine du dépôt), ceux à joindre à la release dans `sortie/release/` |
| `essayer.sh` (facultatif) | en même temps que `construire.sh` | essai sur appareil ou émulateur ; journaux dans `sortie/` |

Aujourd'hui : Estompe sur Android, Windows et macOS (sans `verifier.sh` : une PR ne compile pas l'app Mac), Virage sur Android, rien sur Linux.
`construire.sh` reçoit `KEYSTORE_B64` et `KEYSTORE_PASSWORD` (secrets `<cle>_KEYSTORE_B64` et `<cle>_KEYSTORE_PASSWORD`, `cle` dans `APPS` de `ci-plan.mjs`) sur Android, `TAURI_SIGNING_PRIVATE_KEY` ailleurs.
L'app Windows d'Estompe est compilée depuis Linux, dans l'image `ghcr.io/plblsfr/estompe-ci`.

## `ci.yml` (PR)

- `changelog` : vérifie le format de `changelog.d/` et exige un nouveau fichier ; fichier exempté pour `ci/`, `docs/` et `release/`.
- `front` : version de Node, copies de `@plbls/ui`, tests des scripts communs, liens Markdown, `just lint`, `npm audit` d'Estompe, puis `check`, `test` et `build` de chaque espace npm touché.
- `front-e2e` : sections de l'app selon les permissions (API simulées), réparties sur quatre jobs (dont un pour l'Atelier, qui ouvre et modifie chaque page de sa copie), et la page d'état de Vigie.
- `rust-lint` : une fois pour tout le workspace : version de Rust des Dockerfiles, fmt, clippy, règle « le cœur d'Estompe ne dépend d'aucun bloc », `cargo deny`.
- `rust-test` : jusqu'à trois jobs, `estompe`, `services` (et `commun`) et `entracte-sablier`, avec seulement les services touchés.
  PostgreSQL 17 (sans écriture synchrone sur le disque : la base est jetable) et Redis à côté du runner, une base par test ; ffmpeg et exiftool installés par apt.
- `e2e` : messagerie et vocal de bout en bout avec la vraie API, PostgreSQL, LiveKit et Chromium.
- `natif` : `verifier.sh` de chaque app touchée, un job par plateforme.
- `images` : seulement les images dont le Dockerfile a changé (toutes si `_image.yml`, `ci-essai-image.sh` ou `ci-essai-page.mjs` change, sauf `web`, qui embarque les apps), construites et essayées sans être publiées.
- `ci` : toujours créé ; échoue si un job a échoué ou a été annulé (un job ignoré compte comme réussi).

Une PR ne construit donc ni les images, ni les apps signées : une erreur propre à ces builds apparaît sur la PR de livraison.

## La PR de livraison (`develop` vers `main`)

L'ouvrir quand on veut livrer ; description libre, la CI la remplace. Chaque fusion dans `develop` tant qu'elle est ouverte relance `livraison.yml` (le run précédent est annulé) :

- `version` : écrit les versions (`scripts/estompe/bump-version.mjs` : une montée par élément depuis `main`, minor si une fusion `feat/` l'a touché, sinon patch) et la section de
  `CHANGELOG.md` (`scripts/estompe/changelog.mjs`), met le changelog, la note de version en JSON et les consignes de déploiement dans la description de la PR (`scripts/livraison.mjs`, voir [`release.md`](../release.md)), puis pousse le commit `chore(version)` sur `develop` avec `CI_PAT` (avec `GITHUB_TOKEN`, aucun
  workflow ne partirait). Ce push relance le workflow, qui ne trouve plus rien à changer et continue.
- `controles` : `ci.yml` en entier, sur tout ce qui part ensemble.
- `images`, `natif`, puis `images-natives` (l'image `web`, qui embarque les apps) : construisent un **candidat** par élément à livrer. Son nom contient une empreinte calculée d'après le
  contenu des fichiers dont il dépend : s'il existe déjà, rien n'est reconstruit. Une image n'est publiée qu'après son essai : démarrage avec `deploy/<projet>/.env.example` et un
  PostgreSQL, migrations, `/readyz` ; installeur, dmg et APK servis par l'image `web` (`scripts/ci-essai-image.sh`).
  Les images qui servent un site (`web`, `vigie`, `taniere`) sont aussi ouvertes dans Chromium (`scripts/ci-essai-page.mjs`) : la livraison est bloquée si la page reste vide, si un script
  échoue ou si un fichier manque. Pour `web`, chaque variable lue par `web/estompe/plateforme/docker/40-estompe-config.sh` doit arriver au site avec sa valeur de `plbls.env`, et le site doit appeler l'API ;
  les services extérieurs sont simulés, comme pour une personne non connectée.
- `ci` : le contrôle obligatoire de cette PR.

Les images candidates (`candidat-…`) sont gardées 30 jours par `packages-cleanup.yml`, les apps 90 jours en artefacts GitHub. Un artefact n'est repris que s'il vient d'un run de
`develop` ou de `main` de ce dépôt (`scripts/ci-artefact.mjs`).

## Sur `main`

- `images`, `images-natives` : le candidat reçoit `X.Y.Z` et `latest`. S'il manque (nettoyé), il est construit et essayé à ce moment-là, comme les apps (`natif`).
- `release` :
  - `scripts/ci-tags.sh` pose sur la fusion le tag annoté de chaque version qui n'en a pas encore, un par un, avec `CI_PAT` (jeton d'un admin : le ruleset `tags de livraison` leur réserve la création). Aucun tag existant n'est touché ;
  - `scripts/ci-release.sh` crée une seule release `livraison-AAAA.MM.JJ` (`-2` le même jour) : notes de `scripts/ci-notes.mjs`, `sortie/release/` des apps livrées, archives de `@plbls/ui`. Elle est
    remplie en brouillon puis publiée, car une release publiée est immuable.
- `retention`, `retention-images` (`scripts/ci-retention.mjs`) : gardent les trois dernières releases `livraison-…`, puis les trois derniers tags de chaque composant
  (tous supprimés pour un projet retiré de `COMPOSANTS`) et les trois dernières versions de chaque image : N est `latest`, N-2 est `deprecated` (aussi indiquée dans la release). La release part avant
  son tag, verrouillé tant qu'elle existe. `node scripts/ci-retention.mjs depot --simuler` liste sans supprimer ; pour les images, lancer `packages-cleanup.yml` à la main.

Un run en échec se relance sur `main` (jobs en échec) : ce qui est déjà publié est laissé tel quel. Une livraison sans version montée ne crée ni tag ni release.

## Droits et environnements

- Chaque workflow a `permissions: contents: read` en tête ; un job ne reçoit d'écriture que s'il publie. Un workflow appelé ne peut que réduire les droits de l'appelant ; `_image.yml` n'en déclare pas et prend ceux de l'appelant (`actions: read` à la livraison, pour reprendre les apps).
- `actions/checkout` avec `persist-credentials: false` partout, sauf `version` et `release` de `livraison.yml`, qui poussent le commit de version sur `develop` et les tags avec `CI_PAT`.
- Les valeurs venues d'entrées, de sorties ou de secrets passent par `env:` et sont lues `"$VAR"` dans les scripts, jamais interpolées
  `${{ … }}` dans un `run:`.
- Connexion à ghcr.io : secret `PACKAGES_PAT`, jamais au niveau du dépôt (un `workflow_dispatch` lancé depuis n'importe quelle
  branche y aurait accès), mais dans un environnement :

| Environnement | Branches | Jobs | `PACKAGES_PAT` |
|---|---|---|---|
| `packages` | `main`, `develop` | `_image.yml` hors PR, `estompe-ci-image`, `packages-cleanup.yml` | `write:packages` et `delete:packages` |
| `beta` | toutes, chaque lancement approuvé par le propriétaire | `image` d'`estompe-beta.yml` | jeton distinct, `write:packages` seulement |
| `livraison` | `main`, `develop` | `_natif.yml` en mode `construire` | `read:packages` (avec les secrets de signature) |

`develop` a accès à ces secrets : elle ne contient que du code fusionné par une PR contrôlée. Une PR n'y a pas accès.

`scripts/configurer-github.sh` crée les trois environnements et leurs règles de branche (et le relecteur de `beta`). Reste à la main
(Settings › Environments) : y créer les secrets `PACKAGES_PAT`, puis supprimer le secret `PACKAGES_PAT` du dépôt (Settings › Secrets and
variables › Actions). Jetons : un jeton fine-grained limité aux paquets utiles quand GitHub le permet pour ghcr.io, sinon un PAT classique
du propriétaire des paquets, un par environnement avec les seules portées du tableau. Sans `PACKAGES_PAT`, `_image.yml` ne
peut pas publier ; les autres jobs se rabattent sur `GITHUB_TOKEN`, qui n'écrit que dans les paquets dont l'accès Actions inclut
`plbls.fr` en écriture : les paquets créés par les anciens dépôts le refusent (`denied: permission_denied: read_package`).

## Caches

- Une PR ne lit que les caches de sa branche et de `develop` (branche par défaut) : les caches partagés sont donc écrits sur `develop` par `entretien.yml`, et seulement
  quand leur clé n'existe pas encore (recherche `lookup-only`, quelques secondes sinon).
- Cargo : `rust-lint-v2-` (clippy) et `rust-test-v2-` (tests, et API de `e2e`), clé sur `Cargo.lock` et `rust-toolchain.toml`, repli sur le préfixe.
  `CARGO_INCREMENTAL=0` et sans infos de débogage pour réduire la taille. `cargo-deny` a son propre cache par version.
- Apps natives : `natif-<mode>-<projet>-<plateforme>-`, clé sur les `Cargo.lock` et fichiers Gradle du projet ; `verifier` écrit par `entretien.yml`, `construire` par la PR de livraison.
- npm : `actions/setup-node` avec `node-version-file: .nvmrc` et `cache: npm` (un seul `package-lock.json`).
- Docker : `:buildcache` de chaque image dans le registre, lu et écrit par `livraison.yml`. Le `Dockerfile` Rust compile les
  dépendances dans leur couche (`cargo-chef`). Les paquets sont privés : une PR qui change un Dockerfile construit son image sans cache.
- `Swatinem/rust-cache` non retenu : action tierce de plus à autoriser (`patterns_allowed` de `scripts/configurer-github.sh`) pour un gain
  faible ; `actions/cache` suffit avec des clés communes.

## `entretien.yml`

- `estompe-ffmpeg-miroir` : copie l'archive ffmpeg épinglée dans `apps/estompe/windows/scripts/ffmpeg.json` (autobuild BtbN, purgé en amont au bout d'une
  quinzaine de jours) dans la pré-release `ffmpeg-<tag>` du dépôt (`scripts/estompe/ffmpeg-miroir.sh`, somme SHA-256 vérifiée), d'où `fetch-ffmpeg.mjs` la
  télécharge en premier. Pour changer de ffmpeg, épingler un autobuild encore publié chez BtbN : le miroir est posé à la fusion.
- `estompe-ci-image` : image de job `ghcr.io/plblsfr/estompe-ci`, si `deploy/estompe/ci/` a changé ; incrémenter `:4` dans `entretien.yml`, `deploy/estompe/ci/Dockerfile` et `apps/estompe/windows/ci/construire.sh`.

## Ajouter un projet

- Service Rust : son nom dans `SERVICES_RUST` de `scripts/estompe/version.mjs`, d'où viennent son image, ses tests, sa version et son nettoyage.
  Si le démarrage demande une variable de plus, compléter `scripts/ci-essai-image.sh`.
- App native : ses scripts dans `apps/<projet>/<plateforme>/ci/`, une ligne dans `APPS` et `COMPOSANTS` de `scripts/ci-plan.mjs`, et son dossier dans `ELEMENTS` de `scripts/estompe/version.mjs`. Une plateforme de plus pour une app existante : ses scripts seulement.
- Projet npm : une ligne dans `espaces` de `scripts/ci-plan.mjs`.
- Autre : un booléen dans `ci-plan.mjs` et un job dans `ci.yml`, ajouté aux `needs` de `ci`. Les rulesets ne changent pas.

## Version beta d'une PR (`estompe-beta.yml`)

Pour essayer le front d'une PR branché sur la prod sans l'imposer à tout le monde. Actions → `estompe-beta` → « Run workflow »
sur la branche de la PR (menu « Use workflow from » ; le workflow refuse `main`, `develop` et les tags), avec le numéro de la PR pour nommer le tag `beta-pr<n>`.
La publication (job `image`, environnement `beta`) attend l'approbation du propriétaire du dépôt : elle exécute le build du code de la PR avec `PACKAGES_PAT`.
Le workflow ne récupère jamais le code d'une autre référence que celle où il tourne : le code de la PR ne s'exécute pas avec les droits de `main`. Le workflow lance `check`, les tests et le build du front de la PR,
puis publie `ghcr.io/plblsfr/web:beta` (dernière beta), `beta-pr<n>` et `beta-<sha>`. Il ne touche ni `latest`, ni les tags,
ni les releases, ni les apps Windows et Android. `packages-cleanup.yml` garde `beta` et supprime les autres tags beta chaque semaine.

Côté infra : un service à côté de `web`, avec l'image `ghcr.io/plblsfr/web:beta` et les mêmes variables
(`API_URL`, `GATEWAY_URL`, `VOICE_URL`), port 8080, sur un sous-domaine de `plbls.fr` (le cookie de session est posé sur `.plbls.fr`), par
exemple `beta.plbls.fr`. Ajouter cette origine à `ALLOWED_ORIGINS` de l'API, et à la liste des adresses de retour du gateway
si elle est restreinte. Redémarrer le service après chaque publication pour qu'il prenne la nouvelle image. La beta travaille sur les
données de prod : seul le front change, l'API reste celle de la prod, donc une PR qui modifie l'API ne se teste pas ainsi.
