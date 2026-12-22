# vigie

Backend de Vigie, suivi de disponibilité des services de plbls.fr : documentation fonctionnelle dans [`docs/vigie`](../../docs/vigie/README.md),
routes dans [`openapi.yaml`](../../docs/vigie/openapi.yaml). L'image sert aussi le front, [`web/vigie`](../../web/vigie).

| Module | Rôle |
|---|---|
| `config.rs` | variables `VIGIE_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/vigie/.env.example`](../../deploy/vigie/.env.example)) |
| `routes.rs` | table des routes de l'API, chacune avec une permission ou une exception motivée ; front statique et en-têtes de sécurité |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé et tâches de fond : surveillances à vérifier chaque seconde, manifeste toutes les 10 minutes |
| `sondes.rs` | vérification HTTP ou TCP, passage en panne ou en ligne, agrégat du jour, incidents |
| `surveillances.rs` | administration des surveillances (`vigie:admin`) |
| `statut.rs` | page d'état publique, gardée 10 secondes en mémoire |

## Développement

```sh
just test-vigie      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just vigie-dev-run   # API sur 127.0.0.1:8101, variables de deploy/dev.env
npm run dev --workspace web/vigie   # front, /api transmis à 127.0.0.1:8101
npm run e2e --workspace web/vigie   # e2e Playwright, API simulée
```
