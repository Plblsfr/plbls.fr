# escale

API d'Escale, voyages en voiture de plbls.fr : documentation fonctionnelle dans [`docs/escale`](../../docs/escale/README.md),
routes dans [`openapi.yaml`](../../docs/escale/openapi.yaml).

| Module | Rôle |
|---|---|
| `config.rs`, `reglages.rs` | variables `ESCALE_*` et communes (valeurs dans [`plbls.env`](../../plbls.env), secrets dans [`deploy/escale/.env.example`](../../deploy/escale/.env.example)) |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI (dans les deux sens) |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`, cookie ou Bearer), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé (configuration, base, aegis, Valhalla, limites de débit) et tâches de fond : manifeste toutes les 10 minutes, imports |
| `voyages.rs`, `modele.rs` | voyages, étapes et véhicules : lecture, écriture, validation |
| `partage.rs` | lecture d'un voyage partagé : demande à Estompe (`/internal/escale/partages/{message}`) si le lecteur voit le message |
| `calcul.rs`, `chronologie.rs`, `nuit.rs`, `heure.rs` | découpage en jours, horaires, placement des nuits |
| `valhalla.rs`, `geo.rs` | itinéraires et attributs de trace (Valhalla), distances |
| `peage.rs`, `carburant.rs`, `hebergements.rs` | coûts (péage exact ou estimé, carburant) et hébergements proches |
| `statistiques.rs` | résumés de conduite de Virage mis dans la file de Sablier, effacement |
| `import/` | imports périodiques : prix des carburants, DATAtourisme, tarifs et gares de péage |
| `interne.rs`, `http.rs`, `outils.rs` | santé, disponibilité, `GET /me` ; réponses JSON, erreurs `{error, message}`, limiteur |

## Développement

```sh
just test-escale      # une base jetable par test (TEST_DATABASE_URL, sinon testcontainers)
just escale-dev-run   # 127.0.0.1:8099, variables de deploy/dev.env
```
