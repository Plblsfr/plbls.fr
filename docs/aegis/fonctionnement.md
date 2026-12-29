# Fonctionnement

## Modèle

| Objet | Rôle | Exemple |
| --- | --- | --- |
| **Application** | Service qui déclare ses permissions par manifeste. Clé `[a-z][a-z0-9-]{0,39}` | `estompe`, `entracte`, `regie`, `sablier`, `tirelire`, `griffon`, `pellicule`, `vigie`, `grenier`, `sentinelle`, `aegis` |
| **Type de ressource** | Objet d'une application sur lequel une permission peut être restreinte, avec l'URL interne qui en liste les instances | `estompe:server` |
| **Permission** | Fonctionnalité ou action. Nom complet `application:clé`, catégorie, libellé, type de ressource éventuel, ouverture par défaut | `estompe:vocal.screen` |
| **Règle** | Une permission accordée (`allow`) ou refusée (`deny`) à un sujet, partout (`*`) ou sur une ressource, avec expiration et note facultatives | refus de `estompe:gifs.use` à alice |
| **Rôle** | Paquet nommé de règles, toutes applications confondues | `Équipe films` |
| **Groupe** | Ensemble de comptes ; il reçoit des rôles et des règles comme un compte. Appartenance avec expiration possible | `Modérateurs` |
| **Liaison** | Rôle donné à un compte ou un groupe, partout ou sur une ressource, avec expiration possible | `Modérateur` → alice sur le serveur X |
| **Tout le monde** | Rôle système appliqué à tout compte connecté, non supprimable, non liable | |

Tables : `apps`, `resource_types`, `permissions`, `accounts` (annuaire), `groups`, `group_members`, `roles`, `rules`,
`role_bindings`, `audit_log` (`api/aegis/migrations`). Toute mutation et son entrée de journal sont dans la même transaction.

## Règle de calcul

Sources d'un compte : le rôle « Tout le monde », les rôles liés au compte, ses groupes (leurs rôles et leurs règles) et
ses règles directes. Une source expirée ou une permission obsolète ne compte pas.

```
règles = règles de toutes les sources pour la permission p
une règle deny sur « * » ou sur r  → REFUS
sinon une règle allow sur « * » ou sur r → AUTORISÉ
sinon → REFUS
```

- **Le refus l'emporte toujours**, d'où qu'il vienne. Pour lever un refus, on le supprime.
- Une permission sans type de ressource ne se règle que partout. Une permission typée vérifiée sans ressource ne regarde que `*`.
- Une **liaison avec portée** (`scope_type` = `app:type`, `scope_id`) ne garde, parmi les règles du rôle, que celles dont la
  permission a ce type, restreintes à cette ressource ; les autres règles du rôle sont ignorées pour cette liaison.
- L'**administrateur** a le rôle Keycloak `server.admin_role` (`TANIERE_ROLE`, défaut `administrateur`). Aucune permission aegis ne le donne :
  on ne peut pas se verrouiller dehors. Un jeton de service n'est jamais administrateur.

Forme calculée renvoyée aux applications (`POST /v1/effective`) et mise en cache :

```json
{"sub": "…", "generation": 42, "valid_until": "2026-11-09T18:00:00Z", "permissions": {
  "estompe:access": {"allow": ["*"], "deny": []},
  "estompe:vocal.screen": {"allow": ["*"], "deny": ["srv-1"]}}}
```

Seules les permissions avec au moins un `allow` y figurent. `valid_until` = la plus proche expiration parmi les sources,
bornée par `cache.ttl_secs` (10 min).

## Manifestes

Chaque application envoie son manifeste au démarrage puis toutes les 10 minutes (`PUT /v1/manifest`, jeton lié à cette
application). Inchangé (empreinte SHA-256) : rien n'est écrit. Une permission absente devient **obsolète** : ses règles sont
gardées mais ignorées, elle revient telle quelle si elle réapparaît ; l'administration peut purger les obsolètes. À la
**première** apparition d'une permission `open_default`, une règle `allow *` est ajoutée à « Tout le monde » (journalisée,
auteur `manifeste:<app>`) ; ensuite le manifeste ne touche plus aux règles.

## Annuaire des comptes

`accounts` (sub, e-mail, nom, dernière activité, présence dans Keycloak) est alimenté par :

1. la dernière activité : chaque `POST /v1/effective` d'une application (au plus une écriture par compte et par heure ; l'e-mail et le nom éventuellement transmis sont ignorés, un jeton de service ne peut pas réécrire le profil d'un compte) et chaque appel d'administration, qui enregistre aussi l'e-mail et le nom des en-têtes signés par la passerelle ;
2. la synchronisation Keycloak toutes les `annuaire.sync_minutes` (15) par `GET /internal/users` de la passerelle (liste complète,
   `GATEWAY__INTERNAL__LIST_ALL=true` côté security) ; un compte absent devient « supprimé de Keycloak » ;
3. la recherche de l'administration, qui interroge Keycloak en direct quand l'annuaire ne trouve rien.

Une application le lit par `POST /v1/accounts/lookup` (jeton de service) : nom et présence dans Keycloak des `sub` demandés,
sans e-mail et sans rien inscrire. Avec `emails`, il rend le compte de chaque adresse exacte (partage par adresse de Griffon et de
Pellicule).

L'API d'administration rend les comptes avec leur e-mail partout (journal compris) ; le `sub` reste visible en second.
La liste des comptes met en premier ceux qui n'ont pas `estompe:access` (`can_enter: false`).

## Donner l'accès à Plbls

Les deux rôles habituels sont reconnus à leur nom, « Messagerie » et « Membre complet » : aegis ne les crée pas, et ne donne jamais par ce chemin
un rôle qui contient un droit d'administration. Si aucun des deux ne donne `estompe:access`, rien n'est donné (409 pour l'administrateur).

- **D'un geste** : `POST /v1/admin/accounts/{sub}/access` donne les deux rôles (journal : `access.grant`).

### Accès par invitation

`POST /v1/invited-access`, réservé au jeton d'Estompe, donne ces mêmes rôles à la personne qui ouvre le lien d'un administrateur
(journal : `access.invite`, avec l'auteur du lien et le serveur). À chaque appel, aegis vérifie que l'auteur du lien administre **encore**
les accès : rôle Keycloak `TANIERE_ROLE` relu par `GET /internal/users/{id}/roles` de la passerelle
(même jeton que l'annuaire), et son compte Keycloak est actif, avec un second facteur. Passerelle muette : rien n'est donné. Un compte dont un administrateur s'est déjà occupé (rôle, groupe,
règle ou ligne de journal) n'est jamais ouvert par un lien : un accès retiré ou refusé ne revient pas ainsi.

### Demandes d'accès

Une demande par compte et par permission, dans la table `access_requests`. Estompe la transmet au nom de la personne (`POST /v1/access-requests`) et relit
les siennes (`GET /v1/access-requests?sub=`) ; Tanière les liste et les refuse (`/v1/admin/access-requests`). Une demande dont l'accès est donné disparaît ;
un refus reste, et ferme aussi l'entrée par invitation.

## Suspension

`PUT` et `DELETE /v1/admin/accounts/{sub}/suspension` suspendent ou rétablissent un compte pour tout Plbls : aegis le demande à la passerelle, qui le désactive dans
Keycloak et ferme ses sessions, puis ne donne plus aucun droit au compte et prévient les applications (message `compte`). Un administrateur ne peut pas être suspendu.

## Cache et propagation

```
administration ─► aegis ─► PostgreSQL (vérité)
                    ├─► Redis <prefix>:eff:<génération>:<version>:<sub>   droits calculés, TTL = min(10 min, valid_until)
                    │         <prefix>:generation, <prefix>:ver:<sub>
                    └─► Redis pub/sub <prefix>:invalidation ─► Estompe
```

- Lecture : génération et version du compte lues ensemble, puis Redis, sinon calcul SQL (une requête) puis écriture sous la
  version lue avant le calcul. Redis absent ou en panne : calcul direct, sans erreur ; les échecs de lecture de version,
  d'invalidation et de publication sont journalisés.
- Changement qui touche un compte (règle ou liaison directe, appartenance) : version du compte incrémentée, message `{"type":"compte","sub":"…"}`.
  Un calcul commencé avant le changement écrit sous l'ancienne version, que plus aucune lecture ne consulte.
- Changement large (rôle, groupe, « Tout le monde », manifeste) : génération incrémentée, message `{"type":"tout","generation":n}`.
- Expirations : une tâche par minute journalise `expire` et publie l'invalidation ; `valid_until` garantit déjà qu'aucun cache ne sert un droit expiré.
- Applications : cache mémoire par compte (30 s, borné par `valid_until`), vidé à réception d'un message ; abonnement perdu :
  cache vidé et durée ramenée à 5 s jusqu'à la reconnexion. aegis injoignable et cache vide : **refus**.
  Estompe garde dix minutes les derniers droits et la dernière identité connus d'un compte quand aegis ou le gateway ne répond pas (panne
  réseau ou 5xx, jamais un refus), sans dépasser `valid_until` ni survivre à une invalidation.

## Décisions

- Le système global seulement : les rôles de serveur d'Estompe restent ; aegis leur sert de **plafond** ([fonctionnalites.md](fonctionnalites.md)).
- Un seul niveau d'administration (rôle Keycloak).
- Rôles multi-applications, groupes locaux, refus explicites, expiration, portée sur une ressource.
- Une permission par fonctionnalité et par action sensible, déclarée par le code (pas de faute de frappe possible côté administration).
- Journal d'audit sans limite de durée.
