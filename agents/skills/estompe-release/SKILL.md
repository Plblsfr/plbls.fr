---
name: estompe-release
description: Prépare et publie une release d'Estompe (branche release/…, PR, puis PR de version dont la fusion crée les tags qui publient les paquets, texte de la note de version à publier dans l'administration, suivi des issues livrées). Aucune release GitHub. À utiliser avec /estompe-release.
disable-model-invocation: true
allowed-tools: Bash(git *), Bash(cargo *), Bash(gh *), Bash(node *), Bash(npx *), Bash(npm *), Bash(test *), Bash(rm -r */.ai/GH-*), Read, Edit, Write, Glob, Grep, mcp__github__issue_read, mcp__github__add_issue_comment
---

# Release Estompe

Référence : `docs/estompe/AGENTS.md` (branches, version, GitHub) et `docs/estompe/release.md` (release, tags, notes de version). Ne jamais commiter sur `main`.

Une release ne produit que des paquets : les tags `estompe-api-v*` et `estompe-app-v*` publient les images (`ghcr.io`), l'installeur Windows et l'APK. **Jamais de release GitHub** (`gh release …` interdit). Les notes de version des utilisateurs ne sont plus dans le dépôt : elles se publient dans l'administration d'Estompe (section Nouveautés).

## Conventions
- Jamais de `cd … &&` : lancer cargo et les scripts depuis la racine du worktree, `npm --prefix web/estompe`, `git -C`.
- Issues : `gh issue view|comment|reopen <n> --repo Plblsfr/plbls.fr` (ou les outils MCP `issue_read` et `add_issue_comment`).

## 1. Vérifications préalables
- Dans le dépôt principal : `git fetch origin`, `git switch main`, `git pull`. L'arbre doit être propre (hors `.claude/`, `.ai/` et `.worktree/`), sinon s'arrêter et le dire.
- `gh` connecté : `gh pr list --repo Plblsfr/plbls.fr`. Sinon, s'arrêter et le dire.
- Pour chaque élément livrable, lister les commits depuis son dernier tag : `git log --first-parent --format='%h %s' $(git describe --tags --abbrev=0 --match 'estompe-api-v*')..HEAD`, idem avec `'estompe-app-v*'`. Si aucun, s'arrêter : rien à publier.
- Lire les sections de `CHANGELOG.md` ajoutées depuis le dernier tag (une par PR de version fusionnée), et les fichiers de `changelog.d/` encore en attente (hors `README.md`), et en extraire les références d'issue `(#<n>)`. Pour chacune, `gh issue view <n> --repo Plblsfr/plbls.fr --comments` et lire le dernier commentaire de `/estompe-pr` : lister les critères encore « non vérifié ». Les présenter à l'utilisateur avant de continuer.

## 1 bis. La chaîne de livraison fonctionnera-t-elle ?
Un tag ne se rejoue pas (jamais d'écrasement) : un échec de livraison coûte une version et un cycle complet de PR. Avant de préparer la release, vérifier la chaîne, pas seulement les tests :
- Lister ce qui a changé depuis le dernier tag de chaque élément livré dans `.github/workflows/{livraison,estompe-livraison-app,_image}.yml`, `web/estompe/plateforme/`, `apps/estompe/windows/scripts/`, `apps/estompe/android/scripts/`, `deploy/estompe/`, `deploy/docker-compose.yml` et les Dockerfile : `git diff --stat <dernier-tag>..HEAD -- <chemins>`. Relire chaque changement et suivre le chemin complet : ce que `estompe-livraison-app.yml` ou le job `estompe-api-image` de `livraison.yml` produit, ce que le Dockerfile copie, ce qui est servi.
- Les caches (`actions/cache`) : une clé qui ne dépend pas du fichier modifié restaure l'ancien résultat et saute les étapes conditionnées par `cache-hit`. Vérifier que chaque correctif de la chaîne s'exécute aussi sur cache hit.
- Reproduire en local ce qui peut l'être (`npm --prefix web/estompe run build`, commandes de garde des Dockerfile sur le résultat) et vérifier le contenu livré, pas seulement le code (ex. le bundle web ne contient pas `__TAURI_INTERNALS__`).
- Quand le workflow de livraison ou un Dockerfile a changé depuis le dernier tag, vérifier les exécutions déjà faites (`gh run list --repo Plblsfr/plbls.fr --workflow <fichier>` ; sinon demander à l'utilisateur de lire le dernier run) ou lancer le workflow à la main sur `main` (`workflow_dispatch` : les jobs de build tournent, l'image ne part que sur un tag).
- Ce qui ne peut pas être vérifié avant le tag (build réel de l'image, signature, APK) est dit à l'utilisateur et listé dans la PR de release. Ne pas faire fusionner la PR de version tant qu'une vérification possible reste à faire : sa fusion crée les tags.
- Après le tag : suivre les workflows jusqu'au bout et rendre compte (réussite, échec, ce qui a été réellement livré).

## 2. Versions
- Elles sont calculées par la CI, pas choisies, et montent une seule fois par livraison : la PR de version (`ci/version`) monte chaque élément touché depuis la précédente de minor +1 si au moins une fusion `feat/…` l'a touché, sinon de patch +1, quel que soit le nombre de fusions ; une branche `release/` ne compte pas.
- Fusionner la PR de version lance la livraison : la CI crée aussitôt le tag de chaque élément monté (job `tags` de `livraison.yml`). La faire fusionner par l'utilisateur (« merge ») en dernier, après la PR `release/…`.
- Les prévoir : `node scripts/estompe/bump-version.mjs` (depuis la racine du worktree ; historique complet requis), lire les versions affichées, puis `git checkout -- .version` car le script réécrit `.version`.
- Relever la version API (`api` de `.version`) et la version applis (`web`/`windows`/`android`).
- Le nom de la branche est `release/api-vA.B.C-app-vX.Y.Z` (versions `api` et applis attendues de `.version`), voir `docs/estompe/release.md`. Si le calcul est ambigu, demander avec AskUserQuestion. Ne pas choisir seul.
- Une version majeure se pose à la main (les trois fichiers ci-dessus) : poser la question avant.
- Résultat incohérent : poser la question avec AskUserQuestion.

## 3. Branche et vérifications
- `git worktree add -b release/api-vA.B.C-app-vX.Y.Z .worktree/release origin/main`, puis travailler dans ce worktree (jamais sur `main`).
- Lancer :
  ```sh
  test -n "$TEST_DATABASE_URL"
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test $(scripts/estompe/paquets-cargo.sh)
  cargo deny check
  npm --prefix web/estompe run check
  npm --prefix web/estompe test
  ```
- Les tests Rust ne doivent pas être ignorés (« ignoré : Docker indisponible »). S'arrêter si quelque chose échoue.

## 4. Mise à jour forcée
- Demander avec AskUserQuestion si la release doit être **forcée** (correctif de sécurité, API incompatible, bug bloquant) : par défaut non.
- Si oui, demander la plateforme (toutes, web, android, windows), le **message** affiché à l'utilisateur et, si des clients anciens doivent être bloqués, la **version minimale** (`minVersion`, ex. `0.68.0`).
- Les poser dans `api/estompe/core/updates.json` (champs communs `mandatory`, `minVersion`, `message`, ou surcharge dans `platforms.web|android|windows`). Sans forçage, vérifier que le fichier est revenu à `mandatory: false`, `minVersion: ""`, `message: ""` : une valeur laissée par une release précédente s'appliquerait encore.
- `cargo test -p estompe-core` doit passer. Si `minVersion` est posé, le rappeler dans la PR : l'API refuse (426) les clients plus anciens dès son déploiement.

## 5. Fichiers de release
- `CHANGELOG.md` et `changelog.d/` : ne pas y toucher, la PR de version regroupe les entrées (voir `changelog.d/README.md`). Elle se fusionne après la release.
- Ne pas toucher à `version` dans `tauri.conf.json`.

## 6. Commit, push, PR
- Commit : `chore(release): api-vA.B.C app-vX.Y.Z`.
- `git push -u origin release/api-vA.B.C-app-vX.Y.Z` (ne jamais forcer).
- `gh pr create --repo Plblsfr/plbls.fr --base main --head release/api-vA.B.C-app-vX.Y.Z --title "chore(release): api-vA.B.C app-vX.Y.Z" --body "<corps>"`. Corps : versions et raison du calcul, issues livrées (`#<n>`) et leurs critères non vérifiés, vérifications faites, ce qui n'a pas été vérifié (build Tauri/Windows, images Docker), forçage éventuel, étapes après fusion.
- S'arrêter et demander à l'utilisateur de fusionner en **« merge » classique** (pas de squash ni rebase).

## 7. Après la fusion (l'utilisateur confirme)
- Attendre que la PR de version (`ci/version`) soit à jour avec la fusion de la release, lire ses versions et dire à l'utilisateur tout ce que sa fusion livrera (services et Virage compris). Lui demander de la fusionner en « merge » classique.
- `git switch main && git pull --tags`. Vérifier que les versions de `.version` sur HEAD sont celles de la dernière section de `CHANGELOG.md`. Sinon, s'arrêter et le dire.
- Vérifier que le job `tags` a réussi et que chaque élément monté a son tag (`git tag --points-at HEAD`). L'app native ne se livre pas : projet abandonné, sans version ni workflow de livraison.
- Un tag manque : relancer `livraison.yml` sur `main`, qui ne crée que les tags absents. En dernier recours, `git tag -a <tag> -m "<tag>" <commit de fusion de la PR de version>`, puis `git push origin <tag>` (ce tag seul, jamais `--tags`). `estompe-api-v*` déclenche `livraison.yml` (job `estompe-api-image` : image Rust de l'API), `estompe-app-v*` déclenche `estompe-livraison-app.yml` (images web, installeur, APK).
- Ne pas créer de release GitHub : le tag suffit, les workflows publient les paquets. Suivre les runs (`gh run list --repo Plblsfr/plbls.fr --workflow livraison.yml`, idem `estompe-livraison-app.yml`) et vérifier les paquets publiés (tag `X.Y.Z` des images `ghcr.io/plblsfr/estompe` et `ghcr.io/plblsfr/web`).

## 7 bis. Note de version (si la version applis change)
- Rédiger le texte d'après les sections de `CHANGELOG.md` livrées depuis la note précédente, en ne gardant que ce qui est visible par les utilisateurs, au format d'import de l'éditeur (`docs/estompe/release.md`), dans un bloc de code :
  ```
  # Estompe X.Y.Z — Titre facultatif
  Introduction facultative, une ou deux phrases.
  Attention : avertissement facultatif (donnée perdue, action à faire).

  ## À la une
  - Titre : description (1 à 3 éléments marquants)

  ## Nouveautés
  - Sujet : texte

  ## Améliorations
  - Sujet : texte

  ## Corrections
  - Sujet : texte
  ```
  - `Sujet :` range la ligne dans la tuile de ce sujet (Messagerie, Vocal, Entracte, Voyages, Profil…) ; sans sujet, elle va dans « Général ». Un élément à la une n'est pas répété dans les rubriques.
  - Texte court (140 caractères au plus), en français simple, sans jargon, orienté bénéfice ; rien d'interne (refactorisation, CI, dépendances).
  - Faire relire le texte à l'utilisateur avec AskUserQuestion.
- Le donner à l'utilisateur prêt à coller dans Administration › Nouveautés (« Nouvelle note », puis « Importer un texte »), à relire dans l'aperçu, enregistrer en brouillon puis publier une fois la version déployée. L'agent ne publie pas la note lui-même.
- Si la version applis ne change pas : pas de note, sauf si l'utilisateur la juge utile (poser la question si des changements visibles le justifieraient).

## 8. Issues et nettoyage
- Pour chaque issue livrée (fermée par `Closes #<n>` à la fusion de sa PR) : `gh issue comment` avec le tag et la version. Si un de ses critères n'est pas vérifié : `gh issue reopen` et commentaire listant ce qui reste à vérifier.
- Demander avec AskUserQuestion s'il faut supprimer les worktrees (`git worktree remove .worktree/<slug-court>`), les branches locales et les dossiers `.ai/GH-*` des issues livrées et fermées.

## 9. Sortie
Résumer : versions, raison du niveau, PR, tag(s) posé(s), paquets publiés (ou workflows encore en cours), texte de la note de version à publier dans l'administration, issues fermées et celles rouvertes.

## Règles
- Ne jamais publier si les tests échouent.
- Ne jamais créer de release GitHub.
- Ne jamais écraser ni supprimer un tag existant, ni forcer un push.
- Ne jamais commiter sur `main`.
- Ne jamais deviner sur un point ambigu : poser la question.
- Ne pas ajouter de commentaires dans le code généré.
