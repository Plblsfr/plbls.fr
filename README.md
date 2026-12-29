# plbls.fr
Monorepo :

| Dossier | Contenu |
|---|---|
| `api/` | API et services Rust (workspace Cargo racine) : `commun` (code partagé par security, aegis, entracte, sablier, regie, tirelire, griffon, escale, pellicule, vigie, grenier, sentinelle, taniere et estompe), `security` (auth-gateway), `aegis` (permissions), `entracte` (films et séries, [`docs/entracte`](docs/entracte/README.md)), `sablier` (statistiques, [`docs/sablier`](docs/sablier/README.md)), `regie` (administration des médias, [`docs/regie`](docs/regie/README.md)), `tirelire` (comptes bancaires, [`docs/tirelire`](docs/tirelire/README.md)), `griffon` (notes, [`docs/griffon`](docs/griffon/README.md)), `escale` (voyages en voiture, [`docs/escale`](docs/escale/README.md)), `pellicule` (photos et vidéos, [`docs/pellicule`](docs/pellicule/README.md)), `vigie` (page d'état des services, [`docs/vigie`](docs/vigie/README.md)), `grenier` (suivi du serveur de stockage, [`docs/grenier`](docs/grenier/README.md)), `sentinelle` (journaux et anomalies des services, [`docs/sentinelle`](docs/sentinelle/README.md)), `taniere` (administration de Plbls, [`docs/taniere`](docs/taniere/README.md)), `estompe` |
| `web/` | fronts servis dans les navigateurs (workspace npm racine) : `estompe` (l'app : messagerie et section Entracte ; sa plateforme web, image nginx), `vigie` (page d'état, servie par l'image de `api/vigie`), `taniere` (administration, servie par l'image de `api/taniere`) |
| `apps/` | applications natives : `estompe/windows`, `estompe/android` (Tauri) et leur code commun `estompe/crates`, `virage/android` (GPS et Android Auto, Kotlin : [`docs/virage`](docs/virage/README.md)) |
| `docs/` | documentation, un dossier par projet (`docs/<projet>/`) et les documents transverses |
| `deploy/` | déploiement et dev local ([`deploy/README.md`](deploy/README.md)) : un compose de dev et un de production pour tout le dépôt, `dev.env`, un `.env.example` par projet, realm Keycloak de dev |
| `scripts/` | outillage commun à la racine, scripts d'un projet dans `scripts/<projet>/` |
| `packages/` | bibliothèques partagées (`ui`, `ui-svelte` : composants Svelte et jetons d'Estompe, [catalogue](packages/ui-svelte/COMPOSANTS.md), `deepmerge`) |

Les fichiers transverses d'Estompe sont à la racine : `.version`, `CHANGELOG.md`, `changelog.d/`, `agents/skills/` (lus via `.claude/skills`).
La CI est dans `.github/workflows/`.
L'infrastructure (Keycloak, PostgreSQL, stack média) est dans un dépôt privé.

## npm

Un seul workspace npm à la racine (`packages/ui`, `packages/ui-svelte`, `packages/deepmerge`, `web/estompe`, `web/vigie`, `web/taniere`), un seul `package-lock.json`
et une seule version de Node, celle de `.nvmrc` (reprise par les `engines`, la CI et les images Docker ; `node scripts/check-node.mjs` le vérifie).

```sh
nvm use
npm ci
npm run lint        # chaque projet a les mêmes scripts : lint, check, test, build
npm run check       # inclut check-node et ui:check
npm test
npm run build
npm run ui:sync     # après un changement de packages/ui : recopie @plbls/ui dans estompe
```

Les copies de `@plbls/ui` (`*/vendor/plbls-ui/`) sont générées par `scripts/sync-ui.mjs` : ne pas les modifier à la main,
le job `front` du workflow `ci` échoue si l'une d'elles diffère de `packages/ui`. L'image du CDN se construit
depuis la racine du dépôt (`docker build -f packages/ui/Dockerfile .`).

`packages/deepmerge` est une copie de `deepmerge` 4.3.1 corrigée contre la pollution du prototype (GHSA-gcqx-w48m-w2h4, aucune version
corrigée publiée) : comme elle porte le nom `deepmerge` en version 4.3.2, npm la lie à la place du paquet du registre pour
`@sveltejs/vite-plugin-svelte` et `@rollup/plugin-node-resolve`. Les Dockerfiles qui font `npm ci` la copient avec les autres espaces.

## Dépôt GitHub

Les réglages du dépôt public se posent avec `scripts/configurer-github.sh` (`gh` connecté avec un compte admin du dépôt), relançable sans effet de bord :

- fusion en merge classique seulement, avec le message par défaut (`Merge pull request #N from <compte>/<branche>`, lu par le calcul de version d'Estompe) ;
- `develop`, branche par défaut : toutes les PR y arrivent ; `main` ne reçoit que la PR de livraison, de `develop` vers `main` (contrôle `conventions`) ;
- rulesets `develop` et `main` : PR obligatoire, ni suppression ni force-push, contrôles requis `ci` (job final de `ci.yml`, ou de `livraison.yml` pour la PR de livraison) et `conventions` ; seule la CI, avec le jeton d'un admin, pousse le commit de version sur `develop` ;
- ruleset `tags de livraison` (`*-v*`) : création, déplacement et suppression réservés aux admins, releases immuables ;
- Actions : `GITHUB_TOKEN` en lecture par défaut, approbation des workflows de tout contributeur externe, actions épinglées par SHA ;
  les tags de livraison sont créés par la CI à la fusion de la PR de livraison (`scripts/ci-tags.sh`) ; en secours sous Windows, `scripts/creer-tags.bat` crée les tags annotés `<composant>-vX.Y.Z` sur `origin/main` (menu au clavier `scripts/creer-tags-menu.ps1` pour choisir les services, version proposée depuis `.version`) et les pousse un par un ;
- environnements `livraison` et `packages` (branches `main` et `develop`) pour les secrets de signature ;
- signalement privé des failles, alertes Dependabot, secret scanning avec push protection, CodeQL ;
- mises à jour des dépendances par [Renovate](https://github.com/apps/renovate) (`.github/renovate.json`) : le vendredi soir, au plus une PR pour les correctifs, une pour les mineures et une pour les majeures (branches `ci/renovate-*`) ; les correctifs de sécurité arrivent à part, sans attendre.

Le contrôle `conventions` (`pr-conventions.yml`, `scripts/ci-conventions-pr.mjs`) refuse une PR vers `main` qui ne vient pas de `develop`, une PR dont la branche n'est pas
`<type>/<slug-court>` (type parmi `feat`, `fix`, `chore`, `docs`, `ci` ; slug en minuscules séparé par des tirets, sans numéro de ticket)
ou `release/api-vA.B.C-app-vX.Y.Z` / `release/<composant>-vX.Y.Z`, et une PR sans description.
modifier la description relance le contrôle.

Ni historique linéaire (incompatible avec le merge classique) ni commits signés obligatoires (le commit de version, job `version` de `livraison.yml`, n'est pas signé).

Toute PR lance un seul workflow, `ci.yml`, sans filtre `paths` (un contrôle obligatoire jamais créé bloquerait la PR) : `plan`
(`scripts/ci-plan.mjs`) dit ce que la PR touche, les jobs ne tournent que pour ce qui est touché, et le job final `ci` résume les autres.
La PR de livraison relance tous les contrôles et construit une seule fois les images et les apps ; sa fusion les publie sans les reconstruire, pose les tags et crée une seule release GitHub, dont le texte vient de `CHANGELOG.md` (`livraison.yml`).
Détail : [`docs/estompe/ci.md`](docs/estompe/ci.md).

## Outillage

Le [`justfile`](justfile) est le seul point d'entrée (`just` liste les recettes) : `just lint` (Biome, shellcheck, ruff, liens Markdown internes),
`just check`, `just test`, et les recettes de dev de chaque projet (`just security-dev up`, `just aegis-dev-run`…).
Les consignes pour les agents et les contributeurs sont dans [`AGENTS.md`](AGENTS.md) ; un projet peut le compléter par son propre `AGENTS.md`.
