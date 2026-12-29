# grenier

Backend de Grenier, suivi du serveur de stockage : documentation fonctionnelle dans [`docs/grenier`](../../docs/grenier/README.md),
routes dans [`openapi.yaml`](../../docs/grenier/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs` | variables `GRENIER_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/grenier/.env.example`](../../deploy/grenier/.env.example)) |
| `routes.rs` | table des routes, chacune réservée à Tanière ou avec une exception motivée |
| `garde.rs` | jeton du NAS, jeton de Tanière (`commun::taniere`) |
| `mesures.rs` | réception et validation, dernière mesure, historique, purge à 30 jours |
| `etat.rs` | état partagé et tâches de fond : purge toutes les heures |

```sh
just test-grenier      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just grenier-dev-run   # API sur 127.0.0.1:8102, variables de deploy/dev.env
```
