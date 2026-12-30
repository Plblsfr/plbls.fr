# aegis

Décide qui peut utiliser quoi dans Plbls. Les applications déclarent leurs permissions, un administrateur règle les droits dans [Tanière](../taniere/README.md), les applications lisent le résultat. Logo : [`logo/aegis.svg`](logo/aegis.svg).

```mermaid
flowchart LR
  T[Tanière : Droits et Personnes] -->|règle| A[aegis]
  A --> P[(PostgreSQL)]
  A <--> C[(Redis : droits calculés)]
  G[Passerelle security] -->|comptes Keycloak| A
  X[Applications] -->|manifeste| A
  A -->|droits d'un compte| X
  C -->|« ce compte a changé »| X
```

| Document | Contenu |
|---|---|
| [fonctionnement.md](fonctionnement.md) | qui a droit à quoi, cache, invitations, suspension |
| [integration.md](integration.md) | brancher une application, mise en service |
| [fonctionnalites.md](fonctionnalites.md) | permissions d'Estompe, page générée |

Code : [`api/aegis`](../../api/aegis/README.md). Routes : `GET /openapi.json`, généré depuis le code.
