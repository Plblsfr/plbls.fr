# auth-gateway

Passerelle de connexion, en Rust avec Redis. Fonctionnement : [`docs/security`](../../docs/security/README.md).

| Sujet | Fichiers |
|---|---|
| Keycloak | `oidc.rs`, `connexions.rs` (évènements) |
| Sessions, cookie ou Bearer | `session.rs`, `auth.rs`, `origin.rs` |
| Identité transmise | `identity.rs`, et `api/commun/src/identite.rs` |
| Routes, relais | `routes/` |
| Services relayés | `config/routes.toml`, compris dans l'image |

## Lancer

```sh
just security-dev up       # Redis, Keycloak, Mailpit, service d'écho
just security-dev start    # passerelle en arrière-plan
just security-dev down     # tout arrêter ; reset efface aussi les volumes
```

| Adresse locale | Quoi |
|---|---|
| http://localhost:8180 | Keycloak, `admin` / `admin` |
| http://localhost:8025 | e-mails reçus |
| http://localhost:8080/auth/login?redirect=http://localhost:3000/ | connexion, avec `demo` / `demo` ou `admin` / `admin` |

Les routes de dev sont dans `config/dev.toml`.

## Tester

`just test-security` pour les tests Rust. Sans `TEST_REDIS_URL`, ceux de la connexion sont ignorés. `just security-test-all` enchaîne tout, passerelle lancée. Chaque route doit être couverte par `api/security/bruno/` (`just security-coverage`).

## Réglages

Dans l'ordre, le dernier l'emporte : `plbls.env`, `config/default.toml`, le fichier `GATEWAY_CONFIG`, les variables `GATEWAY__SECTION__CLE`.
