# Changelog par PR

Chaque PR ajoute **un fichier** `changelog.d/<sujet>.md` (le nom de la branche sans préfixe, ex. `sondages-multiples.md`).
Il alimente les trois parties de la PR de release : changelog, note de version, déploiement.

```md
- [x] Sondages à choix multiples (#190). On coche plusieurs réponses. Non fait : … Non vérifié : …

## Note
- Nouveauté : Sondages : cochez plusieurs réponses à la fois.

## Déploiement
- Avant : créer le compartiment `sondages` dans le stockage S3
- Après : relancer le calcul des votes
```

| Partie | Pour qui | Règles |
|---|---|---|
| Première ligne | changelog | titre de 80 caractères au plus, texte de 300 au plus (« Non fait » et « Non vérifié » ne comptent pas et restent dans `CHANGELOG.md`) |
| `## Note` | utilisateurs | `- À la une`, `Nouveauté`, `Amélioration` ou `Correction`, puis `: Sujet : texte`. Vouvoiement, sans jargon ; sujet de 24 caractères au plus, ligne de 140 au plus |
| `## Déploiement` | qui déploie | `- Avant :` ou `- Après :` le redéploiement, 140 caractères au plus ; les commandes vont dessous, dans un bloc de code décalé de deux espaces |

- Rien à dire dans une partie : écrire `Rien`, seul. Les deux titres `##` sont obligatoires.
- **Ne pas écrire dans `## Déploiement`** ce que la CI trouve seule en comparant `develop` à `main` : compose à recopier, variables à ajouter, services à redéployer et leur ordre.
- La CI vérifie le format (job `changelog` de `ci.yml`, `node scripts/estompe/changelog.mjs --verifier` en local).
  Les branches `ci/`, `docs/` et `release/` sont dispensées du fichier, mais elles l'ajoutent si elles demandent une action au déploiement.
- Ne pas modifier `CHANGELOG.md` à la main : la CI y regroupe ces fichiers à la release (voir [`docs/estompe/release.md`](../docs/estompe/release.md)).
