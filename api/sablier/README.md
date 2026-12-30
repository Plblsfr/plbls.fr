# sablier

API des statistiques. Fonctionnement : [`docs/sablier`](../../docs/sablier/README.md). Routes : [`openapi.yaml`](../../docs/sablier/openapi.yaml).

## Où ajouter

| Pour ajouter | Modifier |
|---|---|
| une route | `routes::table()` avec sa garde, et `openapi.yaml` : un test compare les deux |
| un type d'évènement | `api/commun/src/evenements.rs`, puis `appliquer` et `lire` du domaine dans `domaines/` |
| une stat de trophée ou de profil | `catalogue.rs` |
| un exploit | `exploits.rs` |
| une table avec une colonne `sub` | `effacement::tables_personnelles()` et `export::sections()` |

- `appliquer` est appelé une seule fois par évènement, dans la transaction qui écrit l'évènement brut.
- Les fonctions de lecture ne contrôlent aucun droit : l'appelant choisit le `sub` et les `Droits`.
- Le jour courant et l'heure sont des paramètres, pour les tests.

## Lancer et tester

```sh
just sablier-dev-run   # après just dev-up, avec le gateway et aegis
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres TEST_REDIS_URL=redis://localhost:6379 just test-sablier
```

Sans `TEST_REDIS_URL`, les tests de la file sont ignorés. `testutil.rs` fournit les faux gateway, aegis et Estompe, et des personnes prêtes à l'emploi (`diane` a `entracte:access`).
