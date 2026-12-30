# grenier

API du suivi du NAS. Fonctionnement : [`docs/grenier`](../../docs/grenier/README.md). Routes : [`openapi.yaml`](../../docs/grenier/openapi.yaml).

| Sujet | Fichiers |
|---|---|
| Mesures, historique, purge | `mesures.rs` |
| Jetons du NAS et de Tanière | `garde.rs` |
| Nouvelle route | `routes.rs`, et `openapi.yaml` |

```sh
just test-grenier
just grenier-dev-run   # 127.0.0.1:8102
```
