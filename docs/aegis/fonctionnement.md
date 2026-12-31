# Fonctionnement

## Vocabulaire

```mermaid
flowchart LR
  C[Compte] -->|membre de| G[Groupe]
  C -->|liaison| R[Rôle]
  G -->|liaison| R
  E[Tout le monde] --> R2[Règles]
  R --> R2
  G --> R2
  C -->|exception| R2
  R2 -->|autorise ou refuse| P["Permission, ex. estompe:gifs.use"]
```

- Une règle vaut partout, ou pour une seule ressource (un serveur d'Estompe, par exemple).
- Règles, liaisons et appartenances peuvent expirer.
- Chaque changement est journalisé dans la même transaction.
- Les groupes gardent leur effet, mais ne se gèrent plus dans Tanière.

## Règle de calcul

```mermaid
flowchart TD
  A[Toutes les règles du compte pour cette permission] --> B{Un refus, partout ou sur cette ressource ?}
  B -->|oui| N[Refusé]
  B -->|non| C{Une autorisation, partout ou sur cette ressource ?}
  C -->|oui| O[Autorisé]
  C -->|non| N
```

- **Le refus l'emporte toujours.** Pour le lever, on le supprime.
- Un rôle lié à une seule ressource ne donne que ses permissions de ce type.
- L'administrateur est un rôle Keycloak (`TANIERE_ROLE`), jamais une permission : on ne peut pas s'enfermer dehors. Un jeton de service n'est jamais administrateur.

## Manifestes

Une application envoie ses permissions au démarrage, puis toutes les 10 minutes.

| Cas | Effet |
|---|---|
| Nouvelle permission `open_default` | ouverte à « Tout le monde », une seule fois |
| Permission disparue | obsolète : ses règles sont gardées, ignorées, et reviennent avec elle |
| Permission `admin` ou `admin.*` | ignorée, sauf pour Entracte |

## Cache

- Un droit calculé vit 10 minutes au plus, moins s'il expire avant.
- Un changement sur un compte publie `{"type":"compte","sub":"…"}`. Un changement large (rôle, groupe, manifeste) publie `{"type":"tout"}`.
- Chaque application garde les droits 30 secondes. Sans Redis, 5 secondes.
- aegis injoignable et rien en cache : **refusé**. Estompe garde 10 minutes les derniers droits connus, pendant une panne seulement.

## Comptes

- La liste vient de Keycloak, par la passerelle, toutes les `AEGIS__ANNUAIRE__SYNC_MINUTES`.
- Une application lit des noms par `POST /v1/accounts/lookup`. L'adresse e-mail n'est rendue que si on l'a cherchée : ne jamais la montrer à un membre.

### Accès par invitation

```mermaid
flowchart LR
  L[Lien d'un administrateur] --> V{Encore administrateur, avec second facteur ?}
  V -->|oui| D{Compte jamais touché par un administrateur ?}
  D -->|oui| O[Rôles Messagerie et Membre complet]
  V -->|non| N[Rien]
  D -->|non| N
```

Un accès retiré ne revient donc jamais par un lien. aegis ne crée pas ces deux rôles : il les reconnaît à leur nom, et n'en donne jamais un qui contient un droit d'administration.

### Demandes d'accès

Une par compte et par permission. Estompe les transmet, Tanière y répond. Un refus ferme aussi l'entrée par invitation. « Donner l'accès » à Plbls donne les mêmes deux rôles ; s'ils manquent ou n'ouvrent pas Plbls, le compte reçoit le droit d'entrer à part.

## Suspension

Tanière suspend un compte pour tout Plbls : Keycloak le désactive, ses sessions se ferment, aegis ne lui donne plus rien. Un administrateur ne peut pas être suspendu.
