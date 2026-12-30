# sentinelle

API des journaux et des anomalies. Fonctionnement : [`docs/sentinelle`](../../docs/sentinelle/README.md). Routes : [`openapi.yaml`](../../docs/sentinelle/openapi.yaml).

| Sujet | Fichiers |
|---|---|
| Réception, recherche, purge | `journaux.rs` |
| Règles et détection | `regles.rs`, `anomalies.rs` |
| Alertes | `alertes.rs` |
| Adresses bannies | `bannis.rs` |
| Failles | `failles.rs` |
| Nouvelle route | `routes.rs`, et `openapi.yaml` |

```sh
just test-sentinelle
just sentinelle-dev-run   # 127.0.0.1:8103
```
