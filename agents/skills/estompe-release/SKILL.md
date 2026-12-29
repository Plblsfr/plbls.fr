---
name: estompe-release
description: Fait une release de Plbls - ouvre la PR de develop vers main, attend que la CI y écrive le changelog, la note de version en JSON et les consignes de déploiement, puis rend compte. À utiliser quand l'utilisateur demande « fais une release » ou avec /estompe-release.
allowed-tools: Bash(git *), Bash(gh *), Bash(node *), Bash(cargo *), Read, Edit, Write, Glob, Grep
---

# Release

Format de la PR et règles : `docs/estompe/release.md`. La CI écrit tout ; ne jamais rédiger ni corriger la description à la main.

## 1. Vérifier
- `git fetch origin`. Rien à livrer (`git log --first-parent --merges --oneline origin/main..origin/develop` vide) : s'arrêter et le dire.
- PR ouvertes vers `develop` : les citer, sans les fusionner ni les attendre.
- `api/estompe/core/updates.json` : `mandatory: false`, `minVersion: ""`, `message: ""`. Sinon le dire : la mise à jour est imposée aux clients dès le déploiement de l'API.
- Une mise à jour forcée ne se fait que si l'utilisateur la demande : PR `release/api-vA.B.C-app-vX.Y.Z` vers `develop` qui règle ce fichier (`cargo test -p estompe-core`), à fusionner avant l'étape 2.

## 2. Ouvrir la PR
- Si aucune PR de `develop` vers `main` n'est ouverte : base `main`, tête `develop`, titre `chore(release): livraison`, corps `Release en préparation`.
- La CI (`livraison.yml`) monte les versions, écrit la description et construit tout. `conventions` reste rouge jusque-là : c'est normal.

## 3. Attendre et relire
- `ci` et `conventions` verts. Un échec dû à GitHub se relance ; un échec dû au code se corrige par une PR `fix/…` vers `develop`, jamais sur la PR de release.
- Relire la description. Une consigne manque ou une phrase n'est pas claire : la corriger dans `changelog.d/` par une PR vers `develop` ; la CI récrit la description.

## 4. Rendre compte
Un message court : lien de la PR, versions, nombre d'actions avant et après le déploiement, ce qui n'a pas été vérifié. Ne pas recopier la description.
**L'utilisateur fusionne**, en « merge » classique : la fusion crée les tags et la release GitHub.

## 5. Après la fusion
- Suivre `livraison.yml` sur `main` jusqu'au bout. Un tag manque : relancer le workflow, qui ne crée que les absents.
- Issues citées `(#<n>)` dans le changelog livré : commenter avec la version ; rouvrir celles dont un critère reste « non vérifié ».
- L'utilisateur déploie en cochant les cases de la section « Déploiement » de la PR.

## Interdits
Commiter sur `main` ou `develop`, forcer un push, écraser ou supprimer un tag, créer une release GitHub à la main, fusionner sans l'accord de l'utilisateur.
