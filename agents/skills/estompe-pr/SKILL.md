---
name: estompe-pr
description: Finalise un ticket Estompe (issue GitHub) relu - changelog technique, push, pull request GitHub, commentaire sur l'issue, puis suppression du worktree. À utiliser avec /estompe-pr <n>.
argument-hint: <numéro de l'issue>
disable-model-invocation: true
allowed-tools: Bash(git *), Bash(gh *), Bash(*/scripts/estompe/check.sh*), Read, Write, Edit, Glob, Grep, mcp__github__issue_read, mcp__github__add_issue_comment
---

# Pull request du ticket $ARGUMENTS

## Conventions communes
- `<n>` : numéro de l'issue GitHub de `Plblsfr/plbls.fr` donné par `$ARGUMENTS` (`12` ou `#12` : retirer le `#`). Le ticket se désigne par `#<n>`.
- Dossier de travail : `.ai/GH-<n>/` à la racine du dépôt principal (parent de `git rev-parse --path-format=absolute --git-common-dir`). Jamais commité.
- Worktree : `<racine>/.worktree/<slug-court>` (`<racine>` = dépôt principal, branche de `plan.md`).
- GitHub : seul `gh` parle à GitHub (jamais `curl` ni l'API à la main), sauf le push, fait avec `git`.

## 1. Prérequis
- `gh` connecté : `gh pr list --repo Plblsfr/plbls.fr`. Sinon, s'arrêter et le dire.
- Arbre du worktree propre.
- `verify.md` existe et ne contient aucun critère « non vérifié » sans raison notée.
- `<worktree>/scripts/estompe/check.sh` passe sur le `HEAD` actuel (c'est lui, pas le commit de `verify.md`, qui fait foi).
- `plan.md` contient au moins une revue, la dernière a le verdict « prêt pour la PR », et les commits depuis son sha ne sont que les corrections qu'elle demandait (`git log <sha>..HEAD`). Sinon, renvoyer vers `/estompe-code-review <n>`.
- `git fetch origin` : si `origin/develop` a avancé, demander avec AskUserQuestion s'il faut rebaser (puis relancer `check.sh`) ou ouvrir la PR telle quelle.

## 2. Changelog technique
- Obligatoire sauf pour les branches `ci/`, `docs/` et `release/` (la CI échoue sinon).
- Créer `changelog.d/<slug-court>.md` dans le worktree, au format décrit par `changelog.d/README.md` : `- [x] <Titre> (#<n>). Ce qui change. Non fait : … Non vérifié : …`.
- Ne pas toucher à `CHANGELOG.md` : la PR de livraison y regroupe les entrées. Les notes de version des utilisateurs ne sont pas dans le dépôt (administration › Nouveautés).
- Commit : `<type>(<portée>): changelog` (type de la branche).

## 3. Push et PR
- `git -C <worktree> push -u origin <branche>` (ne jamais forcer).
- `gh pr create --repo Plblsfr/plbls.fr --base develop --head <branche> --title "<type>(<portée>): <résumé>" --body "<corps>"`.
- Corps de la PR, construit depuis `.ai/GH-<n>/` :
  - résumé des changements (depuis `plan.md`, section « Approche ») ;
  - tableau des critères (depuis `verify.md`) ;
  - contrôles lancés et résultats ;
  - verdict de la dernière revue et sa section « Non bloquant » ;
  - ce qui n'a pas été vérifié ;
  - dernière ligne `Closes #<n>` (l'issue se ferme à la fusion).
- Fusion attendue en **« merge » classique** (pas de squash ni rebase), pour que la CI calcule la version à partir du préfixe de branche.

## 4. Issue GitHub
- `gh issue comment <n> --repo Plblsfr/plbls.fr --body-file <fichier>` : lien de la PR et tableau **critère → vérifié (preuve) / non vérifié (raison)** repris de `verify.md`.
- `/estompe-release` reprend ce commentaire pour savoir quels critères restent à vérifier.

## 5. Suppression du worktree
- La PR est créée et le commentaire posté sur l'issue : `git -C <racine> worktree remove .worktree/<slug-court>` (arbre propre, branche déjà poussée). Ne pas supprimer la branche.
- Si la PR demande des changements : `/estompe-implement` recrée le worktree depuis la branche.

## 6. Sortie
Résumer : branche, lien de la PR, fichier de changelog, critères non vérifiés, worktree supprimé. Rappeler de fusionner en « merge » classique.

## Règles
- Ne jamais pousser sur `main` ni `develop` ni forcer un push.
- Ne jamais ouvrir de PR si `check.sh` échoue ou si le verdict de revue ne le permet pas.
- Ne supprimer le worktree qu'après la création de la PR ; jamais s'il reste des modifications non commitées.
- Ne jamais deviner sur un point ambigu : poser la question.
