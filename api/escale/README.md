# escale

API des voyages et des trajets de Virage. Fonctionnement : [`docs/escale`](../../docs/escale/README.md). Routes : [`openapi.yaml`](../../docs/escale/openapi.yaml).

## Où regarder

| Sujet | Fichiers |
|---|---|
| Voyages et partage | `voyages.rs`, `modele.rs`, `partage.rs` |
| Calcul | `calcul.rs`, `chronologie.rs`, `nuit.rs`, `valhalla.rs` |
| Coûts | `peage.rs`, `carburant.rs`, `hebergements.rs` |
| Virage | `trafic.rs`, `statistiques.rs` |
| Données publiques | `import/` |
| Nouvelle route | `routes.rs` avec sa garde, et `openapi.yaml` : un test compare les deux |

## Lancer et tester

```sh
just test-escale
just escale-dev-run         # 127.0.0.1:8099
just escale-valhalla-dev    # Valhalla sur 127.0.0.1:8002, région réglée par VALHALLA_TILE_URLS
```
