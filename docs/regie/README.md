# Régie

Un seul endroit pour régler et suivre Radarr, Sonarr, Lidarr, Prowlarr, qBittorrent et cross-seed. L'interface est la page « Médias » de [Tanière](../taniere/README.md). Logo : [`logo/`](logo).

```mermaid
flowchart LR
  T[Tanière] -->|TANIERE_TOKEN| R[regie-api]
  R --> A[Radarr, Sonarr, Lidarr, Prowlarr]
  R --> Q[qBittorrent]
  R --> C[cross-seed]
  R --> F[(REGIE_REGLAGES : outils et clés)]
  R --> D[(REGIE_DEPOTS : dépôts en cours)]
```

| Où | Quoi |
|---|---|
| [`api/regie`](../../api/regie/README.md) | API Rust, sans base de données |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test |
| [`web/taniere/src/sections/regie`](../../web/taniere/src/sections/regie) | interface |

## Outils

- La liste, les adresses et les clés se règlent dans Tanière et vont dans `outils.json`, sous `REGIE_REGLAGES`. Ce volume contient des clés : ne jamais le partager avec un autre service.
- Les variables `REGIE_*_URL` et `REGIE_*_CLE` ne servent que de départ, tant que ce fichier n'existe pas.
- Six outils sont pilotés. Les autres (Bazarr, Jellyfin…) sont seulement surveillés.
- Éteindre un outil le retire de la page et garde ses réglages. Régie n'arrête aucun conteneur.
- Entracte garde ses propres variables pour Radarr et Sonarr.

Aucune réponse ne contient de clé, d'adresse ni de chemin, sauf dans les réglages des outils.

## Téléchargements

- En direct : l'appel attend le prochain changement, 20 secondes au plus. qBittorrent n'est relu que si quelqu'un regarde.
- qBittorrent injoignable : le dernier état reste affiché, avec l'erreur.
- Une clé refusée fait attendre 30 secondes, puis le double à chaque refus : qBittorrent bannit une adresse après quelques échecs.
- Un même contenu sur plusieurs trackers tient sur une ligne : même taille à l'octet près, ou même nom sans la ponctuation.
- cross-seed ne rend aucun résultat. Un partage trouvé apparaît dans qBittorrent.

## Dépôts

Mettre en partage un contenu que l'on a publié soi-même :

```mermaid
flowchart LR
  A[.torrent] -->|lu et vérifié| B[Fichiers, par morceaux]
  B -->|envoi coupé : reprise| B
  B --> C[Vérification par qBittorrent, à l'arrêt]
  C -->|100 %| D[En partage]
  C -->|incomplet| B
  D --> E[Import par Radarr, Sonarr ou Lidarr]
```

- Rien n'est jamais téléchargé pour compléter.
- Un chemin n'est jamais construit depuis une requête : le dépôt est cherché parmi les dossiers, et les liens symboliques sont refusés.
- Supprimer un dépôt efface son dossier. Les fichiers importés par lien physique restent dans la bibliothèque.

## Mise en service

1. Régie sur le réseau des médias (`MEDIAS_NETWORK`).
2. Volume `regie-reglages` sur `REGIE_REGLAGES`. Sans lui, aucun réglage ne s'enregistre.
3. `TANIERE_TOKEN` (`secret/commun`).
4. qBittorrent 5.2 ou plus : clé dans Préférences › WebUI › API Key. Avant : `REGIE_QBITTORRENT_UTILISATEUR` et `REGIE_QBITTORRENT_MOT_DE_PASSE`.
5. Dépôts : `REGIE_DEPOTS` **sur le même système de fichiers que les bibliothèques**, visible de qBittorrent et des *arr (`REGIE_DEPOTS_QBITTORRENT`, `REGIE_DEPOTS_ARR` si le chemin diffère), et `REGIE_GID` pour un groupe commun. Sinon l'import copie au lieu de lier.

Variables : [`variables.toml`](../../variables.toml).
