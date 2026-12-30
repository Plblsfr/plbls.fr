# security

Porte d'entrée de Plbls : connexion, sessions et relais vers les services. Keycloak garde les comptes et la page de connexion. Le navigateur ne voit jamais un jeton. Logo : [`logo/`](logo).

```mermaid
flowchart LR
  W[Web] -->|cookie| G[Passerelle security]
  N[Apps et extension] -->|Bearer| G
  G -->|identité signée| S[Services]
  G <--> R[(Redis : sessions)]
  G <--> K[Keycloak]
  N -->|connexion PKCE| K
```

| Document | Contenu |
|---|---|
| [endpoints.md](endpoints.md) | routes et codes d'erreur |
| [security.md](security.md) | règles de sécurité à ne pas casser |
| [keycloak.md](keycloak.md) | réglages de Keycloak |

Code : [`api/security`](../../api/security/README.md).

## Se connecter

**Sur le web**

```mermaid
sequenceDiagram
  participant N as Navigateur
  participant G as security
  participant K as Keycloak
  N->>G: /auth/login?redirect=…
  G->>N: vers Keycloak (state, nonce, PKCE)
  N->>K: identifiants
  K->>N: /auth/callback?code=…
  N->>G: code
  G->>K: échange du code
  G->>N: cookie de session, retour à la page
  N->>G: /api/… avec le cookie
  Note over G: renouvelle le jeton tout seul
```

`/auth/register` suit le même chemin, avec la page d'inscription.

**Dans une app** : le navigateur du système ouvre Keycloak (jamais une webview), l'app échange le code elle-même, garde ses jetons dans le coffre du système et appelle avec `Authorization: Bearer`.

| Client | Retour de Keycloak |
|---|---|
| Mobile | schéma privé, `fr.plbls.app:/oauth2redirect` |
| Windows | `http://127.0.0.1:<port>/callback` |
| Extension | `https://<extension-id>.chromiumapp.org/`, jetons en mémoire seulement |

## Relayer vers un service

Un bloc `[[routes]]` par service dans `api/security/config/routes.toml` :

| Champ | Rôle |
|---|---|
| `prefix`, `strip_prefix` | chemin public, retiré ou non avant de transmettre |
| `upstream` | variable de l'adresse interne, ex. `$AEGIS_URL` |
| `public` | `true` : pas de connexion exigée, identité donnée si elle existe |
| `roles` | au moins un de ces rôles, sinon 403 |
| `forward_token` | transmet aussi le jeton (rare) |

En-têtes ajoutés, toujours retirés de la requête reçue :

| En-tête | Contenu |
|---|---|
| `X-User-Id` | `sub` de Keycloak |
| `X-User-Name`, `X-User-Email` | encodés en pourcentage |
| `X-User-Roles` | rôles du realm, et `client:role`, séparés par des virgules |
| `X-Client-Id` | client qui a ouvert la session |
| `X-Identity-Ts`, `X-Identity-Sig` | heure et signature HMAC, avec `GATEWAY_IDENTITE_SECRET` |
| `X-Request-Id` | suivi d'une requête |

Le service vérifie la signature et une heure de moins de 60 secondes : `verify` dans `api/commun/src/identite.rs`. Changer la signature oblige à déployer la passerelle et ces services ensemble.
