# aegis

API des permissions. Fonctionnement : [`docs/aegis`](../../docs/aegis/README.md).

| Sujet | Fichiers |
|---|---|
| Calcul des droits | `moteur.rs`, `cache.rs` |
| Base et journal | `stockage.rs`, `journal.rs` |
| Invitations et demandes | `acces.rs` |
| Comptes de Keycloak | `annuaire.rs` |
| Jetons | `auth.rs` |
| Expirations, synchronisation | `taches.rs` |
| Routes | `routes/`, et `routes/admin/` pour Tanière |

```sh
just dev-up && just aegis-dev-run   # 127.0.0.1:8091
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres TEST_REDIS_URL=redis://localhost:6379 cargo test -p aegis
```
