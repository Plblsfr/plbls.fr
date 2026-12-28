---
name: estompe-code-review
description: Revue d'un ticket Estompe (issue GitHub), au plus deux passes - revue 1 par trois relecteurs (qualité, sécurité, conformité) avec filtrage ; revue 2 ciblée sur les corrections. Rapport ajouté à .ai/GH-<n>/plan.md. À utiliser avec /estompe-code-review <n>.
argument-hint: <numéro de l'issue>
disable-model-invocation: true
allowed-tools: Agent, Bash(git *), Bash(gh issue view *), mcp__github__issue_read, Read, Edit, Glob, Grep
---

# Revue du ticket $ARGUMENTS

Rôle : orchestrer les relecteurs et consolider. Aucune correction. **Au plus deux revues par ticket** : ce qui est trouvé au-delà devient une issue, pas un tour de plus.

## Conventions communes
- `<n>` : numéro de l'issue GitHub de `Plblsfr/plbls.fr` donné par `$ARGUMENTS` (`12` ou `#12` : retirer le `#`). Le ticket se désigne par `#<n>`.
- Dossier `.ai/GH-<n>/` à la racine du dépôt principal (parent de `git rev-parse --path-format=absolute --git-common-dir`). Worktree `<racine>/.worktree/<slug-court>` (branche de `plan.md`).

## 1. Prérequis et mode
- `brief.md`, `plan.md`, `verify.md` et le worktree existent, arbre propre, au moins un commit au-dessus de `origin/develop`. `verify.md` absent : s'arrêter, renvoyer vers `/estompe-implement`.
- `git fetch origin` ; base = `git -C <worktree> merge-base origin/develop HEAD`.
- Compter les sections « Revue » de `plan.md` :
  - **0 → revue 1** : diff complet `<base>...HEAD` ;
  - **1 → revue 2** : diff des seules corrections, `<sha de la revue 1>..HEAD` ;
  - **2 → refuser** : dire que le plafond est atteint et renvoyer vers `/estompe-pr`.

## 2. Relecteurs
Un seul message, outil Agent (`general-purpose`), lecture seule (`git -C <worktree> diff|log|show|grep`, lecture de fichiers). Ils reçoivent des chemins et des consignes, pas l'avis de la session. Référence : `<worktree>/docs/estompe/AGENTS.md`.

Consignes communes :
- Ne signaler que ce qui est **prouvable dans ce diff** (citer la ligne et le scénario qui échoue). Pas de goût personnel, rien de ce qu'un linter ou `check.sh` attrape déjà, pas de remarque « par principe ». Dire explicitement si rien n'est à signaler.
- Chaque remarque : gravité, fichier:ligne, problème, scénario concret d'échec, correction attendue, confiance (haute / moyenne).
- Gravités : **bloquant** = bug, faille, perte de données, critère non tenu ; **important** = défaut réel mais contournable ; **mineur** = tout le reste.

Revue 1 :
- **Qualité** : erreurs et cas limites non gérés, duplication d'un helper ou d'un composant existant (`packages/ui-svelte/COMPOSANTS.md`), élément d'interface fait deux fois sans être unifié, cohérence avec `docs/estompe/AGENTS.md`, tests absents pour une logique non triviale ou placés dans un nouveau fichier alors qu'un existe, commentaires ajoutés (interdits).
- **Sécurité** : contrôle d'accès côté serveur, validation des entrées, injections et XSS, fuites de secrets ou de données, migrations et anciens clients, dépendances ajoutées, déni de service évident.
- **Conformité** : lire l'issue (`gh issue view <n> --repo Plblsfr/plbls.fr --comments`), `brief.md`, `plan.md`, `verify.md`. Chaque critère `C*` est-il tenu, le hors périmètre respecté, les étapes réellement faites ? Une preuve de `verify.md` qui ne tient pas est un bloquant.

Revue 2 : un seul relecteur, qui ne reçoit que le diff des corrections et la liste des corrections de la revue 1. Il vérifie que chacune est résolue et que les corrections n'ont rien cassé. **Il ne cherche pas de nouveaux défauts** dans le reste du code.

## 3. Filtrage
- Fusionner les doublons, garder la gravité la plus haute.
- Vérifier soi-même dans le code **chaque** remarque bloquante ou importante ; écarter (en le notant) celles qui sont fausses, non reproductibles, ou de confiance moyenne sans scénario.
- Le reste (mineurs, « à améliorer ») ne bloque pas et n'est pas à corriger : le lister dans « Non bloquant » pour la PR.

## 4. Rapport
Ajouter à la fin de `.ai/GH-<n>/plan.md`, sans toucher au reste :

```markdown
## Revue N — AAAA-MM-JJ (commit <sha court>)

### Remarques retenues
### Écartées
- <remarque> : <pourquoi>
### Non bloquant (pour la PR)
### Corrections à faire
- [ ] R<N>.1 [bloquant|important] <fichier:ligne> — <correction attendue>
### Verdict
à corriger | prêt pour la PR
```

- Verdict « prêt pour la PR » s'il ne reste aucun bloquant ni important. Les mineurs ne sont jamais des corrections.
- Revue 2 avec un bloquant encore ouvert : verdict « à corriger » ; l'utilisateur décide (corriger à la main, ou accepter et ouvrir une issue).

## 5. Sortie
Remarques par gravité, verdict. « À corriger » après la revue 1 : `/estompe-implement <n>` puis `/estompe-code-review <n>` (revue 2). « Prêt » : `/estompe-pr <n>`.

## Règles
- Ne jamais modifier le code, commiter ni pousser. Ne jamais effacer une revue précédente.
