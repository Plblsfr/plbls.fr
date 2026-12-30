# regie

API de l'administration des médias. Fonctionnement : [`docs/regie`](../../docs/regie/README.md). Routes : [`openapi.yaml`](../../docs/regie/openapi.yaml).

| Sujet | Fichiers |
|---|---|
| Outils et leurs réglages | `outils.rs` |
| Santé, disques | `sante.rs`, `disques.rs` |
| Radarr, Sonarr, Lidarr, Prowlarr | `arr.rs`, `fiche.rs` |
| qBittorrent | `qbittorrent.rs`, `suivi.rs`, `telechargements.rs` |
| Cross-seeds | `crossseed.rs` |
| Dépôts | `depots.rs`, `bencode.rs` |
| Nouvelle route | `routes.rs`, et `openapi.yaml` : un test compare les deux |

```sh
just test-regie      # services simulés, sans base ni Docker
just regie-dev-run   # 127.0.0.1:8094
```
