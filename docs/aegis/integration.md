# Intégration

## Brancher une application

1. **Jeton** : `AEGIS_TOKEN_<APPLICATION>`, dans Vault, donné à l'application et à aegis. Il n'ouvre que cette application.
2. **Manifeste**, au démarrage puis toutes les 10 minutes :

   ```http
   PUT /v1/manifest
   Authorization: Bearer <jeton>

   {"app": "estompe", "name": "Estompe",
    "resource_types": [{"key": "server", "name": "Serveur", "list_url": "http://estompe-api:8080/internal/aegis/resources/server"}],
    "permissions": [{"key": "vocal.screen", "category": "Vocal", "label": "Partage d'écran",
                     "description": "…", "resource_type": "server", "open_default": true}]}
   ```

3. **Droits d'un compte**, à garder jusqu'à `valid_until` au plus :

   ```http
   POST /v1/effective
   {"sub": "<sub Keycloak>"}
   → {"sub": "…", "generation": 3, "valid_until": "…",
      "permissions": {"estompe:gifs.use": {"allow": ["*"], "deny": []}}}
   ```

4. **Changements** : s'abonner à `<AEGIS_REDIS_PREFIX>:invalidation` et vider son cache.
5. **Ressources**, si un type est déclaré : `GET <list_url>?q=&ids=` rend `[{"id", "name"}]`, 50 au plus. L'hôte doit être dans `AEGIS__RESSOURCES__ALLOWED_HOSTS`, sinon tout le manifeste est refusé.

En cas d'erreur réseau : **refuser**. En Rust, `api/commun` fait déjà le manifeste et le client HTTP.

## Autres routes

| Route | Réponse |
|---|---|
| `POST /v1/check` | une permission, un compte |
| `POST /v1/check/batch` | parmi 500 comptes, ceux qui l'ont |
| `POST /v1/accounts/lookup` | noms de comptes ; adresses exactes avec `emails` |
| `POST /v1/accounts/search` | comptes dont le nom ou l'adresse contient un texte |
| `GET /v1/administrators/{sub}` | administrateur avec second facteur ? |
| `GET /v1/administrators`, `/v1/access-requests`, `/v1/invited-access` | Estompe seulement |

## Qui utilise aegis

| Application | Permissions | À savoir |
|---|---|---|
| Estompe | [catalogue](fonctionnalites.md) | aegis plafonne aussi les rôles de serveur |
| Entracte | `access`, `request`, `download`, `admin` | seule à garder une permission `admin` |
| Sablier, Tirelire, Escale, Pellicule | `access` | |
| Virage | `access` | déclarée par `escale-api`, avec son propre jeton ; `escale:access` ne l'ouvre pas |
| Régie, Vigie, Grenier, Sentinelle | aucune | n'acceptent que [Tanière](../taniere/README.md) |

Les partages (album, voyage, film) sont décidés par l'application, pas par aegis.

## Mise en service

1. Déployer aegis : base `aegis`, Redis, route `/api/aegis` de la passerelle, jeton de chaque application.
2. Passerelle : `GATEWAY__INTERNAL__LIST_ALL=true`, pour la liste des comptes.
3. Donner le rôle Keycloak `administrateur` aux administrateurs.
4. Démarrer les applications, puis dans Tanière › Droits créer un rôle avec `estompe:access` et les accès voulus.

Variables : [`variables.toml`](../../variables.toml).
