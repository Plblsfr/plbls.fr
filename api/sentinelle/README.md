# sentinelle

Backend de Sentinelle, journaux et anomalies de tous les services : documentation fonctionnelle dans [`docs/sentinelle`](../../docs/sentinelle/README.md),
routes dans [`openapi.yaml`](../../docs/sentinelle/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs` | variables `SENTINELLE_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/sentinelle/.env.example`](../../deploy/sentinelle/.env.example) et [`deploy/.env.example`](../../deploy/.env.example)) |
| `routes.rs` | table des routes, chacune réservée à Tanière ou avec une exception motivée |
| `garde.rs` | jetons d'envoi des services et de l'analyse, jeton de Tanière (`commun::taniere`) |
| `journaux.rs` | réception et validation des lignes, recherche, purge |
| `regles.rs`, `anomalies.rs` | règles de détection et leurs phrases ; détection, vue d'ensemble |
| `alertes.rs` | message groupé aux administrateurs, par Estompe |
| `failles.rs` | failles reçues du workflow `sentinelle-analyse` |
| `etat.rs` | état partagé et tâches de fond : détection et alertes chaque minute, purge toutes les heures |

L'envoi, côté services, est dans `api/commun/src/journal.rs`.

```sh
just test-sentinelle      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just sentinelle-dev-run   # API sur 127.0.0.1:8103, variables de deploy/dev.env
```
