# CI et livraison

```mermaid
flowchart LR
  A[PR vers develop] -->|contrôles de ce qui change| D[develop]
  D --> L[PR de livraison vers main]
  L -->|versions, changelog, tous les contrôles, images et apps candidates| M[main]
  M -->|numéros, tags, une release| P[Publié]
```

Rien n'est reconstruit à la fusion : le candidat essayé est celui qui part.

| Workflow | Quand | Rôle |
|---|---|---|
| `ci.yml` | chaque PR, et par `livraison.yml` | contrôles |
| `pr-conventions.yml` | chaque PR | nom de branche, branche visée, description |
| `livraison.yml` | push sur `develop` et `main` | candidats, puis publication |
| `entretien.yml` | push sur `develop` | caches, image de job, miroir de ffmpeg |
| `estompe-beta.yml` | à la main | front d'une PR en `web:beta` |
| `sentinelle-analyse.yml` | chaque matin | failles connues |
| `packages-cleanup.yml` | chaque semaine, et après une livraison | vieilles images |

Contrôles obligatoires : `ci` et `conventions` (`scripts/configurer-github.sh`).

## Une PR

`scripts/ci-plan.mjs` compare la PR à sa base et dit quoi lancer. Pas de filtre `paths` : un contrôle obligatoire jamais créé bloquerait la PR. Modifier `ci.yml` ou `ci-plan.mjs` lance tout.

| Job | Contrôle |
|---|---|
| `changelog` | nouveau fichier dans `changelog.d/`, sauf `ci/`, `docs/`, `release/` |
| `front` | lint, liens, types, tests et build des espaces touchés |
| `front-e2e` | interface, avec des API simulées |
| `rust-lint`, `rust-test` | fmt, clippy, `cargo deny` ; tests des services touchés |
| `e2e` | messagerie et vocal avec la vraie API et LiveKit |
| `natif` | `verifier.sh` des apps touchées |
| `images` | seulement si un Dockerfile change |
| `ci` | échoue si l'un d'eux échoue ; un job ignoré compte comme réussi |

**Une PR ne construit ni les images ni les apps signées.** Une erreur propre à ces builds n'apparaît que sur la PR de livraison.

## La livraison

Procédure : [`release.md`](../release.md).

- Chaque fusion dans `develop` relance `livraison.yml` tant que la PR est ouverte.
- Un candidat porte l'empreinte de ses fichiers : déjà construit, il est repris. Les images sont gardées 30 jours, les apps 90.
- Une image n'est publiée qu'après un essai : démarrage, migrations, `/readyz`. Celles qui servent un site sont ouvertes dans Chromium.
- Sur `main` : numéro et `latest`, un tag par composant, une release `livraison-AAAA.MM.JJ`. Un échec se relance : ce qui est publié n'est pas refait.
- Trois versions sont gardées. La plus ancienne est `deprecated`.

## Apps

`apps/<projet>/<plateforme>/ci/`, trouvé par sa seule présence :

| Script | Quand | Rôle |
|---|---|---|
| `verifier.sh` | PR qui touche l'app | tests, lint, compilation |
| `construire.sh` | livraison | app signée, dans `sortie/` et `sortie/release/` |
| `essayer.sh`, facultatif | livraison | essai sur appareil ou émulateur |
| `cadence.json`, facultatif | livraison | nombre de jours entre deux constructions livrées |

L'app Mac n'a pas de `verifier.sh`. L'app Windows se compile depuis Linux, dans `ghcr.io/plblsfr/estompe-ci`.

### Cadence

Une app longue à construire, comme celle du Mac, n'est pas refaite à chaque livraison.

```mermaid
flowchart LR
  V["Nouvelle version de l'app"] --> J{"Dernière construction livrée depuis « jours » ?"}
  J -->|oui| C[Construite]
  J -->|non| F{"Mise à jour forcée, plus récente qu'elle ?"}
  F -->|oui| C
  F -->|non| R["Reprise telle quelle : téléchargement, release et mises à jour"]
```

`scripts/ci-cadence.mjs` décide quand la PR de livraison est préparée et l'écrit dans `livree`, que `main` relit : ne pas modifier `livree` à la main. Pour changer le rythme, changer `jours` (moins de 90, la durée de garde des apps).

## Ajouter un projet

| Projet | Où |
|---|---|
| Service Rust | `SERVICES_RUST` de `scripts/estompe/version.mjs` ; `scripts/ci-essai-image.sh` s'il lui faut une variable de plus |
| Image d'un outil de la stack média | `MEDIAS` de `scripts/estompe/version.mjs`, `deploy/medias/<nom>/Dockerfile`, un essai dans `scripts/ci-essai-image.sh` |
| Image de Keycloak | `deploy/socle/keycloak/`, numérotée à part : 26.8.3 n'est pas la version de Keycloak, qui est dans son `Dockerfile` |
| App | ses scripts, `APPS` et `COMPOSANTS` de `scripts/ci-plan.mjs`, `ELEMENTS` de `version.mjs` |
| Projet npm | `espaces` de `ci-plan.mjs` |
| Autre | un booléen dans `ci-plan.mjs`, un job dans `ci.yml`, ajouté aux `needs` de `ci` |

## Sécurité

- `permissions: contents: read` en tête. Seul le job qui publie écrit.
- Une valeur venue d'une entrée ou d'un secret passe par `env:`, jamais par `${{ … }}` dans un `run:`.
- `persist-credentials: false`, sauf pour les jobs `version` et `release`.
- Les secrets sont dans des environnements, jamais au niveau du dépôt :

| Environnement | Branches | Secret |
|---|---|---|
| `packages` | `main`, `develop` | `PACKAGES_PAT`, écriture et suppression |
| `beta` | toutes, après approbation | `PACKAGES_PAT` distinct, écriture seule |
| `livraison` | `main`, `develop` | `PACKAGES_PAT` en lecture, clés de signature |

`CI_PAT` pousse le commit de version et les tags : avec `GITHUB_TOKEN`, aucun workflow ne repartirait.

## Caches

Une PR ne lit que les caches de `develop`, écrits par `entretien.yml`. Pour changer de ffmpeg, épingler une version encore publiée chez BtbN : le miroir se fait à la fusion. Si `deploy/ci/` change, augmenter le numéro de l'image dans `entretien.yml`, `deploy/ci/Dockerfile` et `apps/estompe/windows/ci/construire.sh`.

## Essayer une PR en ligne

Actions › `estompe-beta` › « Run workflow » sur la branche, avec le numéro de la PR, puis approuver. L'image `web:beta` se sert à côté de `web`, avec les mêmes variables, sur un sous-domaine ajouté à `ALLOWED_ORIGINS`. **Elle travaille sur les vraies données**, et seul le front change.
