# pellicule

API de Pellicule, photos et vidéos de plbls.fr : documentation fonctionnelle dans [`docs/pellicule`](../../docs/pellicule/README.md),
routes dans [`openapi.yaml`](../../docs/pellicule/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs` | variables `PELLICULE_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets et stockage S3 dans [`deploy/pellicule/.env.example`](../../deploy/pellicule/.env.example)) |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI (dans les deux sens) |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`, cookie ou Bearer), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé et tâches de fond : traitement des médias, manifeste toutes les 10 minutes, purges toutes les heures |
| `envois.rs` | envois par morceaux reprenables, dédoublonnage par SHA-256 |
| `traitement.rs` | exiftool, ffmpeg, ffprobe, heif-convert : métadonnées, miniature, aperçu, copie vidéo ; nouvel essai en cas d'échec |
| `chiffrement.rs` | AES-256-GCM par blocs de 1 Mio, clé dérivée par objet, lecture d'une plage |
| `stockage.rs` | client S3 minimal (PUT en flux, GET d'une plage, DELETE), signature AWS V4 |
| `objets.rs` | dépôt chiffré d'un fichier et lecture déchiffrée en flux |
| `medias.rs`, `lecture.rs` | chronologie, favoris, archive, rotation, corbeille ; fichiers servis avec `Range` |
| `synchro.rs` | `GET /sync` et suppressions venues du téléphone (seuil de confirmation) |
| `albums.rs` | albums, médias d'album, partages par adresse e-mail |
| `corbeille.rs` | `DELETE /trash` et purge après `PELLICULE_CORBEILLE_JOURS` jours |

Tests : `just test-pellicule` (PostgreSQL par `TEST_DATABASE_URL` ou testcontainers, S3 simulé). Les tests du traitement réel sont
ignorés si ffmpeg ou exiftool manquent.
