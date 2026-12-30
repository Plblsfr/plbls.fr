# vigie

API et page d'état. Fonctionnement : [`docs/vigie`](../../docs/vigie/README.md). Routes : [`openapi.yaml`](../../docs/vigie/openapi.yaml). Front : [`web/vigie`](../../web/vigie).

| Sujet | Fichiers |
|---|---|
| Vérifications et incidents | `sondes.rs` |
| Réglage des surveillances | `surveillances.rs` |
| Page publique | `statut.rs` |
| Nouvelle route | `routes.rs`, et `openapi.yaml` |

```sh
just test-vigie
just vigie-dev-run                  # 127.0.0.1:8101
npm run dev --workspace web/vigie
npm run e2e --workspace web/vigie
```
