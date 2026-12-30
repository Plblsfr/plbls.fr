# Release et livraison

« Fais une release » veut dire : ouvrir la PR de `develop` vers `main`. La CI écrit sa description, toujours la même :

| Partie | Contenu | D'où ça vient |
|---|---|---|
| **Changelog** | nouveautés, corrections, versions | première ligne de chaque `changelog.d/*.md` |
| **Note de version (JSON)** | ce que voient les utilisateurs, à coller dans Plbls › Administration › Nouveautés, « Importer un texte » | `## Note` de chaque fichier |
| **Déploiement** | 1. Préparer, 2. Déployer dans l'ordre, 3. Finir, en cases à cocher | compose et variables comparés entre `main` et `develop`, versions montées, et `## Déploiement` de chaque fichier |

- Script : `scripts/livraison.mjs`. Format des fichiers : [`changelog.d/README.md`](../changelog.d/README.md).
- Contrôles : le job `changelog` refuse une PR vers `develop` dont un fichier est mal écrit ; `conventions` refuse la PR de release si une partie manque, si le JSON est faux ou si une étape n'a pas de cases.
- Une correction se fait dans `changelog.d/`, par une PR vers `develop` : la description est récrite à chaque fusion. Cocher les cases après la fusion dans `main`.
- Ordre du déploiement : `taniere` depuis Coolify (elle ne se redéploie pas elle-même, puis elle peut remplir les variables et lancer la suite ; un compose se recopie toujours dans Coolify), Redis, `auth-gateway`, `aegis`, les autres ensemble, `web` en dernier.
- Une variable est demandée si elle est nouvelle pour un service, d'après son compose ou, s'il charge `env_file: .env`, d'après `variables.toml`, et absente de `plbls.env`. Une variable retirée n'est pas signalée.

## Procédure

1. Vérifier qu'il y a quelque chose à livrer (`git log --first-parent --merges --oneline origin/main..origin/develop`), citer les PR encore ouvertes vers `develop` sans les attendre,
   et contrôler `api/estompe/core/updates.json` : `mandatory: false`, `minVersion: ""`, `message: ""`, sauf mise à jour forcée demandée.
2. Ouvrir la PR : base `main`, tête `develop`, titre `chore(release): livraison`, corps `Release en préparation`. La CI monte les versions, écrit la description et construit tout ;
   `conventions` reste rouge jusque-là. Ne jamais rédiger ni corriger la description à la main.
3. Attendre `ci` et `conventions` verts. Un échec de GitHub se relance ; un échec du code se corrige par une PR `fix/…` vers `develop`.
4. Rendre compte : lien, versions, nombre d'actions avant et après le déploiement, ce qui n'a pas été vérifié. La personne fusionne, en « merge » classique.
5. Après la fusion, suivre `livraison.yml` sur `main` jusqu'au bout. S'il manque un tag, relancer le workflow : il ne crée que les absents.

## Version montée à la livraison

La version de chaque élément (`api` et `app` pour Estompe ; `security`, `aegis`, `entracte`, `sablier`, `regie`, `tirelire`,
`escale`, `pellicule`, `vigie`, `grenier`, `sentinelle`, `taniere`, `ui` pour les services ; `virage` pour l'appli GPS), stockée dans `.version`, monte **une seule fois par livraison**, quand on fusionne la PR de livraison
(`develop` vers `main` ; versions écrites par le job `version` de `livraison.yml` avec `scripts/estompe/bump-version.mjs`). Pour chaque élément touché
par les fusions en attente depuis la précédente PR de livraison :

| Fusions en attente qui touchent l'élément | Effet à la livraison |
|---|---|
| au moins une branche `feat/…` | version **minor** +1 (0.2.3 → 0.3.0), même avec 20 `fix/…` à côté |
| seulement `fix/…`, `chore/…`, `docs/…`, `ci/…`, autres | version **patch** +1 (0.2.3 → 0.2.4), quel que soit leur nombre |
| `release/…` | **ne compte pas** : réservé à la PR qui prépare une release |
| majeure | **à la main** : modifier la valeur dans `.version` |

Une journée de 20 correctifs et 3 fonctionnalités donne donc 1.0.0 → 1.1.0. Le nombre dépend du moment où l'on livre, plus de celui des fusions.

Détails :
- Éléments concernés = dossiers modifiés par la fusion : `api/estompe/` → api ; `web/plbls/` (front web, PWA et image `plateforme/`), `web/socle/`, `web/apps/`,
  `apps/estompe/windows/`, `apps/estompe/android/` et `apps/estompe/crates/` → app, une seule version pour toutes les interfaces.
  Un élément absent de `.version` part de 0.0.0.
- Services : `api/<service>/` → ce service (et `web/vigie/` → vigie, `web/taniere/` → taniere) ; `api/commun/` → tous les services Rust ; `packages/ui/` → ui.
  Les fichiers `.md` de ces dossiers ne comptent pas pour un service.
  La CI recopie leur version dans `api/<service>/Cargo.toml`, `Cargo.lock`, `packages/ui/package.json` et `package-lock.json` : ne plus y modifier
  la version à la main (pour une majeure, modifier `.version`). Le tag `<service>-vX.Y.Z`, créé par la CI, reprend la version fusionnée par la PR de livraison.
- Virage : `apps/virage/` → virage, lue dans `.version` par Gradle au build ([`docs/virage`](virage/README.md#livrer-une-version)).
  Une fusion qui ne touche que `docs/`, `scripts/`, la CI… ne change rien.
- Quand la PR de `develop` vers `main` est ouverte, et à chaque fusion tant qu'elle l'est, la CI écrit sur `develop` un commit « chore(version) » : `.version` (toutes les fusions depuis
  la dernière modification de `.version` sur `main`), les manifestes des services, et les entrées de `changelog.d/` regroupées dans une section de `CHANGELOG.md`. Elle récrit aussi la description de la PR.
  Elle relance alors tous les contrôles et construit les images et les apps à livrer. La fusionner (« merge ») au moment de livrer : la CI crée aussitôt les tags et la release.
  Ne pas modifier `.version` dans une autre PR, sauf pour une version majeure (les fusions pas encore comptées repartent alors de cette valeur).
  Au build, `bump-version.mjs --apply` recopie la version `app` dans `tauri.conf.json`, `Cargo.toml` et `Cargo.lock` de `windows` et `android`
  (l'espace de travail seulement) ; l'app ne propose la mise à jour que si la version publiée a augmenté.
- Le nom de la branche est lu dans le message du commit de fusion de GitHub (« … from <compte>/feat/x »). **Fusionner en
  « merge » classique** : en squash ou rebase, le nom est perdu et la fusion compte comme un patch.
- Choisir le préfixe selon l'effet voulu : une fonctionnalité visible par les utilisateurs → `feat/`.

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
Exemple vécu (`app-v0.84.3`) : `tauri build` écrasait `web/plbls/dist` (alors `frontend/dist`) (le site servait le build Windows) et le cache de l'installeur, dont la clé ignore le workflow, sautait la reconstruction du front web.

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
