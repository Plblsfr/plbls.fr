# plbls.fr

Tout Plbls dans un dépôt : API en Rust, interfaces en Svelte, apps natives.

```mermaid
flowchart LR
  A[Web, Windows, Mac, Android] --> S[security : connexion]
  S --> E[Services]
  E --> AE[aegis : droits]
  E -->|évènements| SA[sablier : statistiques]
  E -->|journaux| SE[sentinelle]
  T[taniere : administration] --> AE & SE
```

## Services

| Service | Rôle |
|---|---|
| [`estompe`](docs/estompe/README.md) | messagerie, vocal, cinéma, IA locale, clips |
| [`entracte`](docs/entracte/README.md) | films et séries |
| [`sablier`](docs/sablier/README.md) | statistiques |
| [`tirelire`](docs/tirelire/README.md) | comptes bancaires |
| [`escale`](docs/escale/README.md) | voyages en voiture |
| [`virage`](docs/virage/README.md) | GPS Android et Android Auto |
| [`pellicule`](docs/pellicule/README.md) | photos et vidéos |
| [`security`](docs/security/README.md) | connexion et relais |
| [`aegis`](docs/aegis/README.md) | droits des comptes |
| [`taniere`](docs/taniere/README.md) | administration de Plbls |
| [`regie`](docs/regie/README.md) | administration des médias |
| [`vigie`](docs/vigie/README.md) | page d'état |
| [`grenier`](docs/grenier/README.md) | suivi du NAS |
| [`sentinelle`](docs/sentinelle/README.md) | journaux et alertes |

## Dossiers

| Dossier | Contenu |
|---|---|
| `api/<service>` | API Rust ; `api/commun` pour le code partagé |
| `web/` | interfaces servies dans un navigateur : `plbls` (l'app qui réunit tout), `apps/<application>`, `socle` (leur code commun), `taniere`, `vigie` |
| `apps/<projet>` | apps natives |
| `packages/` | `ui` et `ui-svelte` ([catalogue](packages/ui-svelte/COMPOSANTS.md)), `deepmerge` |
| `docs/<projet>` | documentation ; `docs/erreurs` : erreurs déjà commises |
| [`deploy/`](deploy/README.md) | dev et production |
| `scripts/` | outillage |
| `changelog.d/`, `CHANGELOG.md`, `.version` | versions |

L'infrastructure (Keycloak, PostgreSQL, stack média) est dans un dépôt privé.

## Commencer

```sh
nvm use && npm ci
just                # liste des recettes
scripts/check.sh    # tout contrôler avant de pousser
```

Règles de travail : [`AGENTS.md`](AGENTS.md). CI : [`docs/estompe/ci.md`](docs/estompe/ci.md). Livrer : [`docs/release.md`](docs/release.md).

`packages/deepmerge` est une copie de `deepmerge` 4.3.1 corrigée (GHSA-gcqx-w48m-w2h4). Sa version 4.3.2 fait que npm la prend à la place de celle du registre.

## Réglages du dépôt GitHub

`scripts/configurer-github.sh`, avec un compte administrateur, relançable sans risque :

- `develop` reçoit toutes les PR, `main` seulement la PR de livraison. PR obligatoire, contrôles `ci` et `conventions`, jamais de force-push.
- Fusion en « merge » classique : le nom de la branche sert au calcul de version.
- Tags de livraison réservés aux administrateurs, releases immuables.
- Actions en lecture seule par défaut, épinglées par SHA.
- Signalement privé des failles, recherche de secrets, CodeQL.
- [Renovate](https://github.com/apps/renovate) le vendredi soir, au plus une PR par type. Les correctifs de sécurité arrivent sans attendre.
