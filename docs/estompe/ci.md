# CI / CD (GitHub Actions)

La CI est commune au monorepo (`.github/workflows/` à la racine) : un workflow pour les PR, un pour la livraison après fusion,
un pour les apps natives d'Estompe. Runners GitHub (`ubuntu-latest`).

| Workflow | Quand | Rôle |
|---|---|---|
| `ci.yml` | toute PR (un push annule le run précédent de la PR) | contrôles de ce que la PR touche, puis job final `ci` |
| `pr-conventions.yml` | toute PR, et à chaque modification de sa description | nom de branche et description (`scripts/ci-conventions-pr.mjs`) |
| `livraison.yml` | push sur `main`, tags `aegis-v*`, `entracte-v*`, `sablier-v*`, `regie-v*`, `tirelire-v*`, `griffon-v*`, `escale-v*`, `pellicule-v*`, `vigie-v*`, `grenier-v*`, `sentinelle-v*`, `security-v*`, `ui-v*`, `estompe-api-v*`, lancement manuel | publie ce que la fusion a changé, sans rejouer les tests |
| `estompe-livraison-app.yml` | tag `estompe-app-v*` ou lancement manuel (case `beta` : appelle `estompe-beta.yml`) | front web, installeur Windows signé, app Mac, APK, image `ghcr.io/plblsfr/web` (aucune release GitHub) |
| `estompe-beta.yml` | lancement manuel sur la branche d'une PR | check, tests et build du front de la PR, puis image `ghcr.io/plblsfr/web:beta` (et `beta-pr<n>`, `beta-<sha>`) ; ni `latest`, ni tag, ni release |
| `sentinelle-analyse.yml` | chaque matin, ou à la main | failles connues des dépendances et des images, envoyées à Sentinelle ([`docs/sentinelle`](../sentinelle/README.md)) |
| `packages-cleanup.yml` | chaque dimanche, ou à la main | nettoyage des images de `ghcr.io/plblsfr/*` |
| `_changements.yml`, `_image.yml` | appelés par les autres | ce qu'un évènement touche ; build, publication et release d'une image |

Contrôles obligatoires du ruleset `main` (`scripts/configurer-github.sh`) : `ci` et `conventions`. Comme `main` exige une branche
à jour et une fusion classique, le commit fusionné est celui que la PR a testé : `main` ne rejoue pas les tests.

## Ce que touche un évènement (`_changements.yml`)

Les workflows n'ont pas de filtre `paths` (un contrôle obligatoire jamais créé bloquerait la PR). Le job `changements` appelle
`scripts/ci-changements.sh --nom <groupe> <chemins>` pour chaque groupe (préfixe `!` pour exclure, syntaxe glob de git : `**/*.md`
et non `**.md`) et expose une sortie `true`/`false` par groupe. En PR comme sur un push de `main`, il compare le commit de fusion à son
premier parent ; sur un tag ou un lancement manuel, tout est à `true`. En PR, modifier `ci.yml`, `_changements.yml` ou
`scripts/ci-changements.sh` met tout à `true` (et `_image.yml`, les groupes d'image). Les fichiers `*.md` ne déclenchent que
le groupe `lint` (job `front` sans espace npm : liens Markdown internes et `just lint`) et le contrôle de changelog d'Estompe : une PR de
documentation seule ne lance que `conventions`, ce `front` léger (et `changelog` si elle touche un dossier d'Estompe).

| Groupe | Chemins | Jobs |
|---|---|---|
| `rust` | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, tout `Dockerfile`, `api/**` (membres du workspace) | `rust-lint` |
| `estompe_api` | `api/estompe/**`, `deploy/estompe/.env.example`, `docs/estompe/openapi.yaml`, `scripts/estompe/paquets-cargo.sh`, fichiers Cargo racine, `.dockerignore` | `rust-test` (Estompe), `estompe-e2e`, `estompe-api-image` ; sur `main` : image `:edge` de l'API |
| `image_dictee` | `api/estompe/dictee/**`, `api/commun/**`, fichiers Cargo racine, `plbls.env` | `estompe-dictee-image` ; sur `main` : image `:edge` de la dictée |
| `catalogue_permissions` | `api/estompe/core/src/catalogue.rs`, `docs/aegis/fonctionnalites.md` (générée, vérifiée par un test) | `rust-test` (Estompe) |
| `aegis_server` | `api/aegis/**`, `api/commun/**`, fichiers Cargo racine | `rust-test` (aegis, avec PostgreSQL et Redis ; commun) |
| `security_server` | `api/security/**`, `api/commun/**`, fichiers Cargo racine | `rust-test` (security avec Redis et un faux Keycloak ; commun) |
| `entracte_server` | `api/entracte/**`, `api/commun/**`, `docs/entracte/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Entracte, avec PostgreSQL et ffmpeg ; commun) |
| `sablier_server` | `api/sablier/**`, `api/commun/**`, `docs/sablier/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Sablier, avec PostgreSQL et Redis ; commun) |
| `regie_server` | `api/regie/**`, `api/commun/**`, `docs/regie/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Régie, services simulés ; commun) |
| `tirelire_server` | `api/tirelire/**`, `api/commun/**`, `docs/tirelire/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Tirelire, avec PostgreSQL ; commun) |
| `griffon_server` | `api/griffon/**`, `api/commun/**`, `docs/griffon/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Griffon, avec PostgreSQL ; commun) |
| `pellicule_server` | `api/pellicule/**`, `api/commun/**`, `docs/pellicule/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Pellicule, avec PostgreSQL, ffmpeg et exiftool ; commun) |
| `vigie_server` | `api/vigie/**`, `api/commun/**`, `docs/vigie/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Vigie, avec PostgreSQL ; commun) |
| `grenier_server` | `api/grenier/**`, `api/commun/**`, `docs/grenier/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Grenier, avec PostgreSQL ; commun) |
| `sentinelle_server` | `api/sentinelle/**`, `api/commun/**`, `docs/sentinelle/openapi.yaml` (vérifié par un test), fichiers Cargo racine | `rust-test` (Sentinelle, avec PostgreSQL ; commun) |
| `estompe_tauri` | `apps/estompe/**` (`windows`, `android`, `crates/core`) | `estompe-tauri`, `estompe-macos` |
| `estompe` | `{api,web,apps,docs,deploy,scripts}/estompe/**`, `.version`, `CHANGELOG.md`, `changelog.d/**`, `agents/**` | `changelog` |
| `lint` | JS, TS, Svelte, CSS, JSON, shell, Python, Markdown, configs des linters, `scripts/**`, `deploy/docker-compose.yml` et les `.env.example` | `front` (`just lint`, dont les liens Markdown internes) |
| `npm`, `front_*` | fichiers npm racine, `scripts/*` ; chaque projet npm (`web/estompe` compte aussi le TS des apps natives et `scripts/estompe/*.mjs`) | `front` : check, test, build des projets touchés (tous si les fichiers npm racine changent) |
| `image_*` | dossier du projet (et `api/commun/**` pour les images Rust qui en dépendent), fichiers npm et Cargo racine selon l'image | `image-<projet>` (PR : étape de test du Dockerfile et build à blanc ; `main` : `:edge`) |
| `estompe_ci_image` | `deploy/estompe/ci/**` | `livraison.yml` : `estompe-ci-image` |

## `ci.yml` (PR)

- `version-seule` : seul job de la PR de version (branche `ci/version`, `changements` et donc tous les autres jobs sont ignorés) ; échoue si un
  autre fichier que `.version`, les manifestes des services (`bump-version.mjs --fichiers`) et `CHANGELOG.md` change (hors suppression d'entrées de `changelog.d/`, regroupées par `scripts/estompe/changelog.mjs`), si `CHANGELOG.md` perd une ligne, si `.version` n'a pas les éléments `api` et `app`,
  `security`, `aegis`, `entracte`, `sablier`, `regie`, `tirelire`, `griffon`, `escale`, `pellicule`, `vigie`, `grenier`, `sentinelle`, `ui`, `virage` (et aucun autre) au format `x.y.z`,
  ou si un manifeste ne reprend pas la version de `.version` (`bump-version.mjs --manifestes` ne doit rien changer).
- `changelog` : exige un nouveau `changelog.d/*.md` ; exempté pour `ci/`, `docs/`, `release/` et Dependabot.
- `front` : job générique des projets npm (un seul `npm ci` du `package-lock.json` racine) : version de Node, copies de `@plbls/ui`,
  tests des scripts communs, liens Markdown internes (`scripts/check-links.mjs`), `just lint` si le groupe `lint` est touché, `npm audit` d'Estompe, puis `check`, `test` et `build` de chaque
  espace npm touché (sortie `espaces` de `changements`), et pour Estompe l'e2e des sections selon les permissions (`npm run e2e:entracte`, `npm run e2e:regie`, `npm run e2e:sablier`, `npm run e2e:tirelire`, `npm run e2e:pellicule`, `npm run e2e:cinema`, `npm run e2e:defilement` et `npm run e2e:composants`,
  API simulées, Chromium installé par Playwright). Le futur front unique s'y branche en devenant un espace npm de plus (ou le seul).
- `rust-lint` : une seule fois pour tout le workspace : toolchain de `rust-toolchain.toml`, version de Rust des `FROM rust:` des Dockerfiles,
  `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, règle « le cœur d'Estompe ne dépend d'aucun bloc »,
  `cargo deny check`.
- `rust-test` : tests des crates d'Estompe (PostgreSQL 17, port 5432), d'aegis, d'Entracte
  (PostgreSQL 17, ffmpeg installé par apt), de Sablier (PostgreSQL 17 et Redis : consommation de la file d'évènements)
  de Tirelire et de Griffon (PostgreSQL 17), de Pellicule (PostgreSQL 17, ffmpeg et exiftool installés par apt, S3 simulé) et de Régie (sans base), chacun selon son groupe ; ceux de `commun` publient dans le même Redis (émission des évènements).
  Les services tournent à côté du runner : joignables par `localhost` et leur port publié. Une base par test sur un seul serveur.
- `estompe-e2e` : messagerie et vocal de bout en bout (`npm run e2e`) avec la vraie API, PostgreSQL et LiveKit dans Docker, le build du front et
  Chromium ; lancé si l'API ou le front d'Estompe est touché. Cache Cargo propre (`estompe-e2e-v1`).
- `estompe-macos` (runner macOS) : app Mac universelle, installée depuis son dmg et démarrée ; dmg et capture dans l'artefact `app-mac`.
- `estompe-tauri` : tests des apps Tauri (GTK/WebKit), dont ceux des features `overlay-natif` et `instant-replay` (logique sans GPU ; l'éditeur de clips y exporte un clip de synthèse avec le ffmpeg installé par apt), `cargo check` de l'app Android,
  ffmpeg épinglé, puis `cargo check` de l'app Windows pour la cible `x86_64-pc-windows-gnu` avec `instant-replay` (seul contrôle du code Windows du moteur : il n'est jamais exécuté en CI).
- `estompe-api-image` : construit l'image de l'API sans la publier (cache `:buildcache` du registre en lecture), la démarre à côté d'un
  PostgreSQL et attend `GET /readyz` (60 s au plus). Conteneurs et tag portent l'identifiant du run.
- `estompe-dictee-image` : construit l'image de la dictée sans la publier, la démarre sans réseau et attend `GET /healthz` (modèle chargé, 90 s au plus).
- `entracte-image` : construit l'image d'Entracte sans la publier (cache GitHub Actions), la démarre avec `deploy/entracte/.env.example`
  à côté d'un PostgreSQL, attend `GET /readyz`, vérifie ffprobe et le repli sur le CPU d'un mode matériel sans périphérique.
- `sablier-image` : de même pour Sablier (cache GitHub Actions `sablier`), démarrée avec `deploy/sablier/.env.example` sans Redis :
  `GET /readyz` et migration 1 appliquée.
- `tirelire-image` : de même pour Tirelire (cache GitHub Actions `tirelire`), démarrée avec `deploy/tirelire/.env.example` :
  `GET /readyz` et migration 1 appliquée.
- `griffon-image` : de même pour Griffon (cache GitHub Actions `griffon`), démarrée avec `deploy/griffon/.env.example` et une clé de
  chiffrement tirée au hasard : `GET /readyz` et migration 1 appliquée.
- `pellicule-image` : de même pour Pellicule (cache GitHub Actions `pellicule`), démarrée avec `deploy/pellicule/.env.example` et
  une clé de chiffrement tirée au hasard : `GET /readyz` et migration 1 appliquée (le stockage S3 n'est pas joint).
- `vigie-image` : de même pour Vigie (cache GitHub Actions `vigie`), front `web/vigie` compris, démarrée avec `deploy/vigie/.env.example`.
- `grenier-image` : de même pour Grenier (cache GitHub Actions `grenier`), sans front, démarrée avec `deploy/grenier/.env.example`.
- `sentinelle-image` : de même pour Sentinelle (cache GitHub Actions `sentinelle`), sans front, démarrée avec `deploy/sentinelle/.env.example`.
- `regie-image` : construit l'image de Régie sans la publier (cache GitHub Actions `regie`), la démarre avec `deploy/regie/.env.example`
  et attend `GET /healthz` (60 s au plus).
- `image-aegis`, `image-security`, `image-ui` : `_image.yml` sans publication (étape `test` du Dockerfile d'aegis
  et de security, `build` de ui).
- `ci` : toujours créé ; échoue si un job a échoué ou a été annulé (un job ignoré compte comme réussi).

## `livraison.yml` (main et tags)

- `image-<projet>` (`_image.yml`) : après une fusion qui touche le projet, image `:edge` + `:<sha>` ; sur le tag `<composant>-vX.Y.Z`, image
  `:X.Y.Z` + `:latest`, et release GitHub. L'étape de test du Dockerfile n'est pas rejouée.
- `ui-dist` : tag `ui-v*` : archives de `packages/ui/dist` jointes à la release.
- `estompe-api-image` : image `ghcr.io/plblsfr/estompe` (`edge` sur `main`, `X.Y.Z`, `latest`, `sha-…` sur le
  tag `estompe-api-vX.Y.Z`), cache d'image `:buildcache` alimenté ici.
- `estompe-dictee-image` : image `ghcr.io/plblsfr/estompe-dictee`, mêmes tags, publiée avec l'API (tag `estompe-api-vX.Y.Z`).
- `estompe-version` : à chaque fusion dans `main`, recalcule `.version` (éléments d'Estompe et services) d'après toutes les fusions depuis le dernier commit de `main` qui a
  modifié `.version` (une montée par élément : minor si une fusion `feat/` l'a touché, sinon patch ; nom de branche lu dans le message du commit de fusion, voir `docs/estompe/AGENTS.md`), recopie la version des services
  dans leurs manifestes (`api/<service>/Cargo.toml`, `Cargo.lock`, `packages/ui/package.json`, `package-lock.json`), pousse le tout sur la branche unique
  `ci/version` et ouvre ou met à jour la PR « chore(version) » (secret `CI_PAT` : avec `GITHUB_TOKEN`, la PR ne déclencherait aucune CI).
  Une seule PR de version à la fois : des fusions rapprochées, ou un run annulé par la file d'attente, ne perdent aucune montée.
  Pour mettre à jour `ci/version`, il y fusionne `main` en reprenant tout l'arbre de `main` (`git read-tree --reset`) puis ses fichiers de version : un conflit, même sur un fichier supprimé dans `main`, ne le bloque pas.
  Ne fusionner cette PR qu'au moment de livrer : sa fusion pose les tags (job `tags`). Relancé, il ne fait rien de plus. Ignoré si le message du commit contient `[skip ci]`.
- `tags` (`scripts/ci-tags.sh`) : à chaque push sur `main`, cherche la dernière fusion de `ci/version` et pose sur ce commit le tag annoté de chaque version de son `.version` qui n'en a pas encore
  (`estompe-api-v*`, `estompe-app-v*`, `<composant>-v*`), un par un, ce qui lance les livraisons. Aucun tag existant n'est touché ; un run annulé ou en échec est rattrapé par la fusion suivante ou un lancement manuel sur `main`.
  Pousse avec `CI_PAT` : un tag poussé avec `GITHUB_TOKEN` ne lancerait aucun workflow, et le ruleset `tags de livraison` réserve leur création aux admins, donc le jeton doit être celui d'un admin.
- `estompe-ffmpeg-miroir` : copie l'archive ffmpeg épinglée dans `apps/estompe/windows/scripts/ffmpeg.json` (autobuild BtbN, purgé en amont au bout d'une
  quinzaine de jours) dans la pré-release `ffmpeg-<tag>` du dépôt (`scripts/estompe/ffmpeg-miroir.sh`, somme SHA-256 vérifiée), d'où `fetch-ffmpeg.mjs` la
  télécharge en premier. Ne fait rien si la release a déjà l'archive. Pour changer de ffmpeg, épingler un autobuild encore publié chez BtbN : le miroir est posé à la fusion.
- `estompe-ci-image` : image de job `ghcr.io/plblsfr/estompe-ci` ; incrémenter `:4` dans `livraison.yml`, `deploy/estompe/ci/Dockerfile` et `estompe-livraison-app.yml`.
- `cache-rust`, `cache-npm` : écrivent sur `main` les caches lus par les PR (voir plus bas).

Un tag ne déclenche que son composant. Lancé à la main sur `main`, tout est republié (images `:edge`, version, caches).

## Droits et environnements

- Chaque workflow a `permissions: contents: read` en tête ; un job ne reçoit d'écriture que s'il publie. Dans `_image.yml` : `build`
  `contents: read`, `release` `contents: write`. Un workflow appelé ne peut que réduire les droits de
  l'appelant : les jobs `image-*` de `livraison.yml` et de `ci.yml` lui accordent donc `contents: write` (plafond de `release`, qui ne
  tourne que sur un tag ; sur une PR, `build` reste en lecture).
- `actions/checkout` avec `persist-credentials: false` partout, sauf `estompe-version` et `tags`, qui poussent `ci/version` et les tags de livraison avec `CI_PAT`.
- Les valeurs venues d'entrées, de sorties ou de secrets passent par `env:` et sont lues `"$VAR"` dans les scripts, jamais interpolées
  `${{ … }}` dans un `run:`.
- Connexion à ghcr.io : secret `PACKAGES_PAT`, jamais au niveau du dépôt (un `workflow_dispatch` lancé depuis n'importe quelle
  branche y aurait accès), mais dans un environnement :

| Environnement | Branches | Jobs | `PACKAGES_PAT` |
|---|---|---|---|
| `packages` | `main`, tags `*-v*` | `build` de `_image.yml` hors PR, `estompe-api-image` et `estompe-ci-image` de `livraison.yml`, `image` d'`estompe-livraison-app.yml`, `packages-cleanup.yml` | `write:packages` et `delete:packages` |
| `beta` | toutes, chaque lancement approuvé par le propriétaire | `image` d'`estompe-beta.yml` | jeton distinct, `write:packages` seulement |
| `livraison` | `main`, tags `*-v*` | `windows` d'`estompe-livraison-app.yml` (image de job `estompe-ci`), `macos`, `android` | `read:packages` (avec les secrets de signature) |

`scripts/configurer-github.sh` crée les trois environnements et leurs règles de branche (et le relecteur de `beta`). Reste à la main
(Settings › Environments) : y créer les secrets `PACKAGES_PAT`, puis supprimer le secret `PACKAGES_PAT` du dépôt (Settings › Secrets and
variables › Actions). Jetons : un jeton fine-grained limité aux paquets utiles quand GitHub le permet pour ghcr.io, sinon un PAT classique
du propriétaire des paquets, un par environnement avec les seules portées du tableau. Sans `PACKAGES_PAT`, `build` de `_image.yml` ne
peut pas publier ; les autres jobs se rabattent sur `GITHUB_TOKEN`, qui n'écrit que dans les paquets dont l'accès Actions inclut
`plbls.fr` en écriture : les paquets créés par les anciens dépôts le refusent (`denied: permission_denied: read_package`).

## Caches

- Une PR ne lit que les caches de sa branche et de `main` : les caches partagés sont donc écrits sur `main` par `livraison.yml`, et seulement
  quand leur clé n'existe pas encore (recherche `lookup-only`, quelques secondes sinon).
- Cargo (workspace) : deux caches pour tout le workspace, `rust-lint-v2-` (clippy) et `rust-test-v1-` (tests), clé sur `Cargo.lock` et
  `rust-toolchain.toml`, repli sur le préfixe. `actions/cache/restore` puis `save` explicites ; une PR n'écrit que si la clé exacte manque.
  `CARGO_INCREMENTAL=0` et sans infos de débogage pour réduire la taille. `cargo-deny` a son propre cache par version.
- Cargo (apps Tauri) : `tauri-test-v1-`, clé sur leurs `Cargo.lock`, écrit par les PR seulement.
- Cargo (app Mac) : `tauri-mac-ci-` (PR) et `tauri-mac-release-` (livraison), clé sur le `Cargo.lock` de l'app Windows.
- npm : `actions/setup-node` avec `node-version-file: .nvmrc` et `cache: npm` (un seul `package-lock.json`).
- Docker : `type=gha` par image pour `_image.yml`, `:buildcache` dans le registre pour l'API Estompe. Le `Dockerfile` Rust compile les
  dépendances dans leur couche (`cargo-chef`).
- `Swatinem/rust-cache` non retenu : action tierce de plus à autoriser (`patterns_allowed` de `scripts/configurer-github.sh`) pour un gain
  faible ; `actions/cache` suffit avec des clés communes.

## Ajouter un projet

Un groupe de chemins dans `_changements.yml` (et sa sortie), un job conditionné dans `ci.yml` ajouté aux `needs` de `ci` (ou, pour un projet
npm, une ligne dans la liste `espaces`), et s'il publie une image, un job dans `livraison.yml`. Le ruleset ne change pas.

## Version beta d'une PR (`estompe-beta.yml`)

Pour essayer le front d'une PR branché sur la prod sans l'imposer à tout le monde. Actions → `estompe-beta` → « Run workflow »
sur la branche de la PR (menu « Use workflow from » ; le workflow refuse `main` et les tags), avec le numéro de la PR pour nommer le tag `beta-pr<n>`.
La publication (job `image`, environnement `beta`) attend l'approbation du propriétaire du dépôt : elle exécute le build du code de la PR avec `PACKAGES_PAT`.
Le workflow ne récupère jamais le code d'une autre référence que celle où il tourne : le code de la PR ne s'exécute pas avec les droits de `main`. Même chose depuis `estompe-livraison-app` avec la case `beta` cochée :
il appelle `estompe-beta.yml` et ne lance rien d'autre (utile tant qu'`estompe-beta.yml` n'est pas sur `main`, GitHub ne proposant le
lancement manuel que des workflows présents sur la branche par défaut). Le workflow lance `check`, les tests et le build du front de la PR,
puis publie `ghcr.io/plblsfr/web:beta` (dernière beta), `beta-pr<n>` et `beta-<sha>`. Il ne touche ni `latest`, ni les tags,
ni les releases, ni les apps Windows et Android. `packages-cleanup.yml` garde `beta` et supprime les autres tags beta chaque semaine.

Côté infra : un service à côté de `web`, avec l'image `ghcr.io/plblsfr/web:beta` et les mêmes variables
(`API_URL`, `GATEWAY_URL`, `VOICE_URL`), port 8080, sur un sous-domaine de `plbls.fr` (le cookie de session est posé sur `.plbls.fr`), par
exemple `beta.plbls.fr`. Ajouter cette origine à `ALLOWED_ORIGINS` de l'API, et à la liste des adresses de retour du gateway
si elle est restreinte. Redémarrer le service après chaque publication pour qu'il prenne la nouvelle image. La beta travaille sur les
données de prod : seul le front change, l'API reste celle de la prod, donc une PR qui modifie l'API ne se teste pas ainsi.
