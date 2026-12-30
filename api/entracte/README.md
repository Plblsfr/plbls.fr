# entracte

API des films et séries. Fonctionnement : [`docs/entracte`](../../docs/entracte/README.md). Routes : [`openapi.yaml`](../../docs/entracte/openapi.yaml).

## Où regarder

| Sujet | Fichiers |
|---|---|
| Catalogue | `catalogue.rs`, `arr.rs`, `tmdb.rs`, `ffprobe.rs`, `filtre.rs`, `images.rs` |
| Lecture | `lecture.rs`, `flux.rs`, `transcodage.rs`, `materiel.rs`, `sous_titres.rs` |
| Vu, regardé, badges | `progression.rs`, `badges.rs`, `sablier.rs` |
| Intros et génériques | `intros/` |
| Activité du serveur, téléchargements | `activite.rs`, `telechargements.rs` |
| Demandes, Radarr et Sonarr | `demandes.rs`, `gestion.rs`, `arr_gestion.rs` |
| Nouvelle route | `routes.rs` avec sa garde, et `openapi.yaml` : un test compare les deux |

## Lancer et tester

```sh
just entracte-dev-run   # après just dev-up, avec le gateway et aegis
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres just test-entracte
```

Il faut `ffmpeg` et `ffprobe`, sinon les tests d'API sont ignorés. La détection des intros demande le muxer `chromaprint`, ou `fpcalc`.
