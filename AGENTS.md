# plbls.fr

Monorepo de Plbls : API en Rust, fronts en Svelte 5, apps natives. Langue du code, des commits et des PR : le français. Aucun commentaire dans le code.
Carte des dossiers et des services : [`README.md`](README.md). La doc du serveur (adresses IP, Tailscale) est dans le dépôt privé `plbls.fr-infra` : rien de cela ici, ce dépôt est public.

## Commandes

| But | Commande |
|---|---|
| Installer | `npm ci` à la racine (un seul `package-lock.json`) |
| Tout contrôler avant de pousser | `scripts/check.sh` (lint, types, tests du front, puis Rust si la branche y touche) |
| Lint, types, tests du front | `npm run lint`, `npm run check`, `npm test` ; un seul projet : `npm test --workspace web/plbls` |
| Tests Rust d'un service | `cargo test --locked -p <service>` (`auth-gateway` pour `api/security`) |
| Tests Rust d'Estompe | `cargo test --locked $(scripts/estompe/paquets-cargo.sh)` |
| Tests d'interface | `npm run e2e:<section> --workspace web/plbls` (API simulées) |
| Lancer un projet, dépendances de dev | `just` liste les recettes |

- Les tests Rust demandent un PostgreSQL : `TEST_DATABASE_URL`, compte superutilisateur. Sans lui, un test affiche « ignoré : Docker indisponible » et compte comme réussi.
- Les apps Tauri (`apps/estompe/{crates/core,windows,android}`) sont hors du workspace Cargo, avec leur `Cargo.lock` et la toolchain stable : `scripts/check.sh` ne les contrôle pas, `apps/<projet>/<plateforme>/ci/verifier.sh` si.
- Après un changement de `packages/ui` : `npm run ui:sync`. Ne pas modifier les copies `vendor/plbls-ui`.

## Git et PR

- Une demande = une branche = une PR, créée depuis `origin/develop` à jour et visant `develop`. `main` ne reçoit que la PR de livraison.
- Branche `<type>/<slug-court>` : `feat` (visible par les utilisateurs, version mineure), `fix`, `chore`, `docs` ou `ci` (version corrective).
- Commit et titre de PR : `type(portée): résumé`. Ni ligne `Co-Authored-By: Claude`, ni mention « Generated with Claude Code », ni lien de session dans les commits.
- Chaque PR ajoute `changelog.d/<slug-court>.md` ([format](changelog.d/README.md)), sauf `docs/`, `ci/` et `release/`. Toute action à faire au déploiement s'y déclare, dans `## Déploiement`.
- La description dit ce qui a été vérifié et ce qui ne l'a pas été.
- Jamais de push forcé ni de push direct sur `develop` ou `main`. Ne pas modifier `.version` (sauf version majeure) ni `CHANGELOG.md` : la CI les écrit.
- Fusion en « merge » classique : la version se calcule d'après le nom de la branche.
- « Fais une release » : suivre [`docs/release.md`](docs/release.md).

## Règles du code

- **Rien de réglable en dur** : ni domaine, ni URL, ni adresse interne, ni e-mail, ni limite, durée ou modèle. La valeur est dans `plbls.env` et `deploy/dev/dev.env` (un secret dans Vault), sa fiche dans `variables.toml`.
  Pas de valeur de secours : une variable absente ou invalide arrête le service en la nommant (`commun::env`). Une adresse a une seule variable. Exemples et tests : `exemple.fr`.
  Exception : dans les composes, les noms des réseaux Docker et les chemins côté conteneur s'écrivent en clair (Coolify refuse une variable dans un chemin de conteneur).
- **Appels directs entre services** : appeler le service propriétaire de la donnée, jamais un intermédiaire qui ne fait que transmettre. Avant d'ajouter une route, chercher qui possède la donnée et qui l'appelle déjà.
- **Interface** : chercher l'élément dans [`COMPOSANTS.md`](packages/ui-svelte/COMPOSANTS.md) avant d'en créer un, sinon adapter celui qui s'en approche. Un élément fait deux fois entre dans `packages/ui-svelte` ([règles](packages/ui-svelte/README.md#avant-de-créer)). Texte de 12 px au moins (`var(--t-min)`).
- **Migrations SQL** : ajouter un fichier, ne jamais modifier une migration fusionnée. Additives seulement, pour que la version précédente tourne encore.
- **Sécurité** : le serveur valide toute entrée et vérifie les droits ; le client n'est jamais une source de confiance.
- **Tests** : une logique non triviale a son test, dans le fichier de test existant. Un bug se reproduit par un test avant d'être corrigé. Un test attend une condition, jamais un délai fixe.
- **Style** : code dense mis en forme à la main ; ne pas lancer de formateur sur le code non Rust. Rust : versions communes dans `[workspace.dependencies]`, `cargo fmt`, clippy sans avertissement.
- **Scripts** : bash (`set -euo pipefail`) pour enchaîner des commandes, `.mjs` sinon. Pas de nouveau script Python. Un fichier va dans le dossier de son rôle et de son projet.
- **Actions GitHub** : épinglées par SHA complet, droits en lecture par défaut, aucun nom de projet dans les workflows.

## À lire avant de toucher à…

Chercher d'abord dans [`docs/erreurs/`](docs/erreurs/README.md) : un fichier par erreur déjà commise, nommé `<domaine>-<symptôme>.md` (`ls docs/erreurs | grep lecteur`). Une erreur corrigée qui pourrait revenir y ajoute son fichier, dans la même PR.

| Sujet | Document |
|---|---|
| Messagerie, vocal, lecteurs, apps Estompe | [`docs/estompe/developper.md`](docs/estompe/developper.md) : architecture et conventions |
| Nouveau bloc d'Estompe | [`api/estompe/README.md`](api/estompe/README.md), « Ajouter un bloc » |
| Un autre service | `docs/<service>/README.md` |
| CI, nouveau projet | [`docs/estompe/ci.md`](docs/estompe/ci.md) |
| Déploiement, variables | [`deploy/README.md`](deploy/README.md) |

Une route ajoutée ou changée se documente dans `docs/<service>/openapi.yaml`. La documentation décrit l'état actuel, en peu de mots : un schéma mermaid ou un tableau plutôt qu'un paragraphe. L'historique est dans git.
