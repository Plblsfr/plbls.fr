# Release et livraison

- Branche de release : `release/api-vA.B.C-app-vX.Y.Z`, avec les versions `api` et `app` attendues de `.version`.
  Le nom reste unique même avec plusieurs releases par jour ou une release qui ne livre qu'un élément.
- Notes de version (ce que voient les utilisateurs) : rédigées et publiées par un administrateur dans l'administration d'Estompe,
  section **Nouveautés** (permission `estompe:admin.changelog`, routes `/admin/changelog`), jamais dans le dépôt : aucune PR ni déploiement
  n'est nécessaire pour en écrire, corriger ou retirer une.
  - Une note a une version et/ou un titre, une introduction et un avertissement facultatifs, jusqu'à 3 éléments « À la une » (« Titre : description »)
    et trois rubriques (nouveautés, améliorations, corrections), une ligne par élément. Une ligne qui commence par « Sujet : » est rangée dans la tuile de ce sujet, les autres dans « Général ».
  - Brouillon tant qu'elle n'est pas publiée ; publiée, elle apparaît dans Paramètres › Nouveautés de chaque utilisateur avec une pastille
    et un encart jusqu'à ce qu'il l'ait lue (évènement `changelog.published` aux comptes connectés). Plus aucun message privé du compte « Estompe ».
  - Texte court, en français simple, sans jargon, orienté bénéfice. Elle porte en principe la **version applis** livrée.
  - `/estompe-release` propose le texte (d'après les sections de `CHANGELOG.md` depuis la note précédente) ; l'administrateur le colle avec « Importer un texte » dans l'éditeur, le relit en brouillon et le publie une fois la version déployée.
    Format accepté (ou le JSON d'une note) : `# Estompe X.Y.Z — Titre`, l'introduction, `Attention : …`, puis des rubriques `## À la une`, `## Nouveautés`, `## Améliorations`, `## Corrections` d'éléments `- Sujet : texte`.
  - Version majeure : dans la section « Présentation » de l'éditeur, style **Majeure** (en-tête bleu nuit, grand chiffre, illustration SVG modifiable, vide = loup et montagne, éléments à la une numérotés) et, au besoin, un **écran de bienvenue** (1 à 4 étapes). L'app le montre une fois par appareil, à l'ouverture, tant que la note n'est pas lue ; la dernière étape ouvre les nouveautés. Le JSON importé accepte `style`, `big_number`, `illustration` et `welcome`.
- `CHANGELOG.md` : les entrées de `changelog.d/` y sont regroupées par chaque PR de livraison, en une section à ses versions (voir `changelog.d/README.md`) ; la release n'y touche pas.
- Mise à jour forcée : `api/estompe/core/updates.json` (`mandatory`, `minVersion`, `message`, surcharge par `platforms.web|android|windows`).
  L'API refuse (426) les clients sous `minVersion` dès son déploiement. Sans forçage, le fichier revient à `mandatory: false`, `minVersion: ""`, `message: ""`.

Avant toute release, l'agent vérifie la chaîne de livraison (workflows, Dockerfile, caches, contenu produit) et pas seulement les tests : un tag ne se rejoue pas.
Détail : `/estompe-release`, étape « 1 bis ». Exemple vécu (`app-v0.84.3`) : `tauri build` écrasait `web/estompe/dist` (alors `frontend/dist`) (le site servait le build Windows) et le cache de l'installeur, dont la clé ignore le workflow, sautait la reconstruction du front web.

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
