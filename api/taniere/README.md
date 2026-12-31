# taniere

Backend de Tanière, l'administration de Plbls : documentation fonctionnelle dans [`docs/taniere`](../../docs/taniere/README.md),
routes dans [`openapi.yaml`](../../docs/taniere/openapi.yaml). L'image sert aussi le front, [`web/taniere`](../../web/taniere).

| Module | Rôle |
|---|---|
| `config.rs` | variables `TANIERE_*`, `COOLIFY_TOKEN` et communes |
| `routes.rs` | table des routes, chacune réservée à un administrateur ou avec une exception motivée ; front statique |
| `entree.rs` | session, rôle Keycloak, double authentification, `Origin` des écritures |
| `verrou.rs` | verrou par session, en mémoire ; la preuve est vérifiée par security |
| `relais.rs` | chemins autorisés par service, transmission avec `TANIERE_TOKEN` |
| `signalements.rs` | signalements de tous les services, captures, réponse |
| `variables.rs`, `lecture.rs`, `depot.rs` | page Variables : Coolify et GitHub |
| `composes.rs` | composes de `deploy/` comparés à ceux de Coolify, puis écrits |
| `sauvegardes.rs` | page Services : volumes copiés vers le S3 de Coolify |
| `essais.rs` | page Bases de données : essai d'une sauvegarde dans une base temporaire |
| `serveurs.rs` | page Machines, onglet Serveur : ménage Docker et proxy de Coolify |
| `services.rs` | page Services : état, journal, actions et commande dans un conteneur |
| `terminal.rs` | terminal SSH du serveur, relié à la page par WebSocket |
| `postgres.rs` | page Bases de données : lecture des serveurs PostgreSQL, exécution du SQL |
| `attente.rs` | ce qui attend une réponse, tous services confondus |
| `coolify.rs`, `deploiement.rs` | API de Coolify, étapes d'un déploiement, historique |

```sh
just test-taniere      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers), voisins simulés
just taniere-dev-run   # 127.0.0.1:8104, variables de deploy/dev/dev.env
```
