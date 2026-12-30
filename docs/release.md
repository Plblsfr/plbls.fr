# Release et livraison

« Fais une release » veut dire : ouvrir la PR de `develop` vers `main`. La CI fait et écrit le reste.

```mermaid
flowchart LR
  A[Ouvrir la PR] --> B[CI : versions, description, contrôles, images et apps]
  B --> C{ci et conventions verts ?}
  C -->|non| D[Correctif par une PR fix/ vers develop]
  D --> B
  C -->|oui| E[La personne fusionne]
  E --> F[CI : tags et release]
  F --> G[Déployer en suivant la description]
```

## Procédure

1. Vérifier qu'il y a quelque chose à livrer : `git log --first-parent --merges --oneline origin/main..origin/develop`. Citer les PR encore ouvertes, sans les attendre.
2. Contrôler `api/estompe/core/updates.json` : `mandatory: false`, `minVersion: ""`, `message: ""`, sauf mise à jour forcée demandée.
3. Ouvrir la PR : base `main`, tête `develop`, titre `chore(release): livraison`, corps `Release en préparation`. `conventions` reste rouge tant que la description n'est pas écrite.
4. Attendre `ci` et `conventions` verts. Relancer un échec de GitHub, corriger un échec du code.
5. Rendre compte : lien, versions, actions avant et après le déploiement, ce qui n'a pas été vérifié.
6. Après la fusion, suivre `livraison.yml` sur `main`. S'il manque un tag, le relancer : il ne crée que les absents.

**Ne jamais** rédiger la description à la main, ni écraser ou supprimer un tag. En secours, pousser un seul tag, jamais `--tags`.

## Description de la PR

| Partie | D'où elle vient |
|---|---|
| Changelog | première ligne de chaque `changelog.d/*.md` |
| Note de version (JSON) | `## Note` de chaque fichier |
| Déploiement : préparer, déployer, finir | compose, variables et versions comparés à `main`, et `## Déploiement` de chaque fichier |

Pour la corriger, changer le fichier de `changelog.d/` ([format](../changelog.d/README.md)) par une PR vers `develop`. Une variable retirée n'est pas signalée. Ordre du déploiement : `taniere`, Redis, `auth-gateway`, `aegis`, les autres ensemble, `web` en dernier.

## Version montée à la livraison

Chaque élément de `.version` monte **une seule fois** par livraison, selon les branches fusionnées qui touchent ses dossiers :

| Branches | Effet |
|---|---|
| au moins une `feat/` | mineure : 0.2.3 → 0.3.0 |
| seulement `fix/`, `chore/`, `docs/`, `ci/` | corrective : 0.2.3 → 0.2.4 |
| `release/` | aucun |
| majeure | à la main, dans `.version` |

| Dossiers | Élément | Tag |
|---|---|---|
| `api/estompe/` | `api` | `estompe-api-v…` |
| `web/plbls/`, `web/socle/`, `web/apps/`, `apps/estompe/` | `app` : web, Windows, Mac, Linux et Android ensemble ([le Mac suit sa cadence](estompe/ci.md#cadence)) | `estompe-app-v…` |
| `api/<service>/`, et `web/vigie/`, `web/taniere/` | le service | `<service>-v…` |
| `api/commun/` | tous les services Rust | |
| `packages/ui/` | `ui` | `ui-v…` |
| `apps/virage/` | `virage` ([livrer](virage/README.md#livrer-une-version)) | `virage-v…` |

- Un `.md` ne compte pas pour un service.
- La CI recopie les versions dans les manifestes : ne pas les changer à la main.
- **Fusionner en « merge » classique.** En squash, le nom de la branche est perdu et tout devient correctif.

## Note de version

Ce que voient les utilisateurs. Elle s'écrit dans Plbls, jamais dans le dépôt : Administration › Nouveautés, « Importer un texte », coller le JSON de la PR, relire, publier une fois la version en ligne.

- Texte court, en français simple. « Sujet : texte » range la ligne dans ce sujet.
- Jusqu'à 3 éléments « À la une », puis nouveautés, améliorations, corrections.
- Version majeure : style **Majeure**, et un écran de bienvenue de 1 à 4 étapes si besoin.

## Forcer une mise à jour

1. Remplir `mandatory`, `minVersion` et `message` dans `updates.json` (`platforms.web|android|windows` pour une seule plateforme), dans une PR `release/api-vA.B.C-app-vX.Y.Z` vers `develop`, avant la livraison.
2. Dès le déploiement, l'API refuse (426) les apps plus anciennes.
3. Remettre ensuite les valeurs vides.

Pour Android, attendre que la version soit aussi publiée sur le Play Store : sinon ses utilisateurs sont bloqués sans mise à jour à installer.
