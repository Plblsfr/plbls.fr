# pellicule

API des photos et vidéos. Fonctionnement : [`docs/pellicule`](../../docs/pellicule/README.md). Routes : [`openapi.yaml`](../../docs/pellicule/openapi.yaml).

| Sujet | Fichiers |
|---|---|
| Envoi, dédoublonnage | `envois.rs` |
| Miniatures, vidéos | `traitement.rs`, `retouche.rs` |
| Chiffrement et S3 | `chiffrement.rs`, `stockage.rs`, `objets.rs` |
| Photothèque | `medias.rs`, `lecture.rs`, `recherche.rs`, `lieux.rs`, `albums.rs` |
| Visages et étiquettes | `analyse.rs` |
| Téléphone, corbeille | `synchro.rs`, `corbeille.rs` |
| Nouvelle route | `routes.rs` avec sa garde, et `openapi.yaml` : un test compare les deux |

Tests : `just test-pellicule`. Sans ffmpeg ni exiftool, ceux du traitement sont ignorés.
