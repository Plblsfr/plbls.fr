# Règles de sécurité

## Sessions et requêtes

| Sujet | Règle |
|---|---|
| Cookie | `__Secure-plbls_sid`, aléatoire, HttpOnly, Secure, SameSite=Lax. Redis n'en garde que l'empreinte |
| CSRF | écriture avec un cookie : `Origin` autorisée, sinon 403. Déconnexion en POST seulement |
| CORS | seulement plbls.fr, ses sous-domaines et les extensions listées |
| Retour après connexion | seulement vers une origine autorisée |
| Vol de connexion | le `state` est aussi dans un cookie court, exigé au retour |
| Chemins relayés | `.`, `..`, `%2f`, `%5c` et `\` : 400, sinon on sortirait des règles de la route |
| WebSocket | fermé après `server.ws_max_lifetime_secs`, pour vérifier à nouveau les droits |
| Limite par IP | `/auth/login`, `/auth/register` et `/auth/callback`, `rate_limit.auth_per_minute` |

**L'adresse IP** est la dernière de `X-Forwarded-For`. Il faut donc un seul proxy de confiance devant la passerelle. Avec deux proxys, tout le monde partage le même compteur. Sans proxy, le client choisit son IP. Le proxy doit aussi limiter Keycloak, où part le formulaire d'inscription.

## Jetons

- Un jeton doit avoir une signature valide, l'audience `plbls-api` et un client qui porte ce scope.
- Un seul renouvellement à la fois par session, sous verrou Redis. Le verrou dure plus longtemps que l'attente de Keycloak.
- Une session n'est supprimée que si Keycloak **refuse** le jeton (400). Une panne donne 503 et la garde.
- Une nouvelle clé de signature peut être refusée 30 secondes au plus.

## Changer son compte

```mermaid
flowchart LR
  D[Mot de passe, e-mail, double authentification, clé d'accès] --> P[Mot de passe actuel, et code s'il y en a un]
  P --> K[Vérifié par Keycloak, 10 essais par quart d'heure]
  K --> F[Changement]
```

- Une session ouverte ne suffit jamais. Seule exception : retirer la double authentification dans les 10 minutes après une vraie connexion, pour qui a perdu son téléphone.
- Un nouveau mot de passe ferme les autres sessions.
- Une adresse n'est enregistrée qu'après le code reçu : un partage de Pellicule s'ouvre à qui porte l'adresse. « Déjà prise » n'est dit qu'après cette preuve.
- Les mots de passe traversent la passerelle, sans être gardés ni journalisés.

## Routes internes

`/internal/*` demande `GATEWAY_INTERNE_TOKEN` et doit être **bloqué par le proxy public**. Les services ne sont joignables que par le réseau interne.
