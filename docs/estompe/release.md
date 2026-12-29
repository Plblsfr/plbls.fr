# Release et livraison

« Fais une release » veut dire : ouvrir la PR de `develop` vers `main` (`/estompe-release`). La CI écrit sa description, toujours la même :

| Partie | Contenu | D'où ça vient |
|---|---|---|
| **Changelog** | nouveautés, corrections, versions | première ligne de chaque `changelog.d/*.md` |
| **Note de version (JSON)** | ce que voient les utilisateurs, à coller dans Plbls › Administration › Nouveautés, « Importer un texte » | `## Note` de chaque fichier |
| **Déploiement** | 1. Préparer, 2. Déployer dans l'ordre, 3. Finir, en cases à cocher | compose et variables comparés entre `main` et `develop`, versions montées, et `## Déploiement` de chaque fichier |

- Script : `scripts/livraison.mjs`. Format des fichiers : [`changelog.d/README.md`](../../changelog.d/README.md).
- Contrôles : le job `changelog` refuse une PR vers `develop` dont un fichier est mal écrit ; `conventions` refuse la PR de release si une partie manque, si le JSON est faux ou si une étape n'a pas de cases.
- Une correction se fait dans `changelog.d/`, par une PR vers `develop` : la description est récrite à chaque fusion. Cocher les cases après la fusion dans `main`.
- Ordre du déploiement : `taniere` depuis Coolify (elle ne se redéploie pas elle-même, puis elle peut remplir les variables et lancer la suite ; un compose se recopie toujours dans Coolify), Redis, `auth-gateway`, `aegis`, les autres ensemble, `web` en dernier.
- Une variable est demandée si elle est nouvelle pour un service, d'après son compose ou, s'il charge `env_file: .env`, d'après `variables.toml`, et absente de `plbls.env`. Une variable retirée n'est pas signalée.

## Détails

- Branche de mise à jour forcée : `release/api-vA.B.C-app-vX.Y.Z`, avec les versions `api` et `app` attendues de `.version`.
  Le nom reste unique même avec plusieurs releases par jour ou une release qui ne livre qu'un élément.
- Notes de version (ce que voient les utilisateurs) : rédigées et publiées par un administrateur dans Plbls (Administration › Nouveautés),
  Contenu › **Nouveautés** (routes `/admin/changelog`), jamais dans le dépôt : aucune PR ni déploiement
  n'est nécessaire pour en écrire, corriger ou retirer une.
  - Une note a une version et/ou un titre, une introduction et un avertissement facultatifs, jusqu'à 3 éléments « À la une » (« Titre : description »)
    et trois rubriques (nouveautés, améliorations, corrections), une ligne par élément. Une ligne qui commence par « Sujet : » est rangée dans la tuile de ce sujet, les autres dans « Général ».
  - Brouillon tant qu'elle n'est pas publiée ; publiée, elle apparaît dans Paramètres › Nouveautés de chaque utilisateur avec une pastille
    et un encart jusqu'à ce qu'il l'ait lue (évènement `changelog.published` aux comptes connectés). Plus aucun message privé du compte « Estompe ».
  - Texte court, en français simple, sans jargon, orienté bénéfice. Elle porte en principe la **version applis** livrée.
  - L'administrateur colle le JSON de la PR de release avec « Importer un texte » dans l'éditeur, ajoute au besoin un titre et une introduction, le relit en brouillon et le publie une fois la version déployée.
    Autre format accepté : `# Estompe X.Y.Z — Titre`, l'introduction, `Attention : …`, puis des rubriques `## À la une`, `## Nouveautés`, `## Améliorations`, `## Corrections` d'éléments `- Sujet : texte`.
  - Version majeure : dans la section « Présentation » de l'éditeur, style **Majeure** (en-tête bleu nuit, grand chiffre, illustration SVG modifiable, vide = loup et montagne, éléments à la une numérotés) et, au besoin, un **écran de bienvenue** (1 à 4 étapes). L'app le montre une fois par appareil, à l'ouverture, tant que la note n'est pas lue ; la dernière étape ouvre les nouveautés. Le JSON importé accepte `style`, `big_number`, `illustration` et `welcome`.
- `CHANGELOG.md` : les entrées de `changelog.d/` y sont regroupées par chaque PR de livraison, en une section à ses versions (voir `changelog.d/README.md`) ; la release n'y touche pas.
- Mise à jour forcée : `api/estompe/core/updates.json` (`mandatory`, `minVersion`, `message`, surcharge par `platforms.web|android|windows`).
  L'API refuse (426) les clients sous `minVersion` dès son déploiement. Sans forçage, le fichier revient à `mandatory: false`, `minVersion: ""`, `message: ""`.

Avant toute release, l'agent vérifie la chaîne de livraison (workflows, Dockerfile, caches, contenu produit) et pas seulement les tests : un tag ne se rejoue pas.
Exemple vécu (`app-v0.84.3`) : `tauri build` écrasait `web/estompe/dist` (alors `frontend/dist`) (le site servait le build Windows) et le cache de l'installeur, dont la clé ignore le workflow, sautait la reconstruction du front web.

Un tag annoté, créé par la CI sur la fusion de la PR de livraison (job `release` de `livraison.yml`), livre un élément sous forme de paquets (images Docker de
`ghcr.io`, installeur Windows et APK embarqués dans l'image web) :

| Tag | Livre | Version lue dans `.version` |
|---|---|---|
| `estompe-api-vX.Y.Z` | image Docker de l'API (`ghcr.io/plblsfr/estompe`, `latest` + `X.Y.Z`) | `api` |
| `estompe-app-vX.Y.Z` | web (image `ghcr.io/plblsfr/web`), installeur Windows, app Mac, APK Android | `app` |

La fusion de la PR de livraison livre tous les éléments qu'elle monte. La PR `release/…` (mise à jour forcée) se fusionne donc avant elle. Il n'y a plus de tag `v*`.
Elle crée une seule release GitHub, `livraison-AAAA.MM.JJ` (`-2`, `-3` le même jour) : la section de `CHANGELOG.md` sans les « Non fait » et « Non vérifié » (`scripts/ci-notes.mjs`),
les versions livrées avec leurs images, et les fichiers à télécharger des apps livrées.
Ne jamais écraser ni supprimer un tag existant ; en secours, pousser un tag seul (`push origin <tag>`), jamais `--tags`.
