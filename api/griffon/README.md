# griffon

API de Griffon, prise de notes de plbls.fr : documentation fonctionnelle dans [`docs/griffon`](../../docs/griffon/README.md),
routes dans [`openapi.yaml`](../../docs/griffon/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs` | variables `GRIFFON_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/griffon/.env.example`](../../deploy/griffon/.env.example)) |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI (dans les deux sens) |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`, cookie ou Bearer), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé (configuration, base, aegis, coffre de chiffrement) et tâches de fond : manifeste toutes les 10 minutes, purge de la corbeille toutes les heures |
| `acces.rs` | rôle d'une personne sur un dossier ou une note (propriétaire, partage du sous-arbre), limites, verrou des écritures et révision |
| `markdown.rs` | tags, liens `[[…]]` et fichiers `griffon:file/<id>` lus dans le contenu, hors code |
| `dossiers.rs`, `notes.rs` | création idempotente, modification, déplacement, corbeille, restauration ; conflits et copie de conflit |
| `synchro.rs` | `GET /sync` : éléments modifiés depuis un curseur et identifiants visibles |
| `recherche.rs` | `GET /search` : plein texte PostgreSQL (`websearch_to_tsquery`), titre, tag, extraits |
| `partages.rs` | partages par adresse e-mail, en lecture ou en écriture |
| `fichiers.rs` | images et PDF joints, type vérifié par signature, chiffrés sur le volume |
| `chiffrement.rs` | AES-256-GCM (clé dérivée de `GRIFFON_CHIFFREMENT_CLE`, identifiant du fichier en données associées) |
| `corbeille.rs` | `DELETE /trash` et purge après `GRIFFON_CORBEILLE_JOURS` jours |
| `interne.rs`, `http.rs` | santé, disponibilité, `GET /me` ; réponses JSON et erreurs `{error, message}` |

## Développement

```sh
just test-griffon      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just griffon-dev-run   # 127.0.0.1:8098, variables de deploy/dev.env
```
