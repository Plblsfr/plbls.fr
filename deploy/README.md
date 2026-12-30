# Déploiement

Un compose de dev pour tout le dépôt, et un compose de production par service. Ce dépôt est public : ni secret, ni adresse IP, ni chemin du serveur ici. La doc du serveur est dans le dépôt privé `plbls.fr-infra`.

| Fichier | Rôle |
|---|---|
| [`socle/`](socle) | production : `postgres`, `redis`, `keycloak` ([son image](../docs/security/keycloak.md#image)) |
| [`applis/`](applis) | production : les services de Plbls, et ceux qu'ils sont seuls à utiliser (`livekit`, `valhalla`, `photon`…) |
| [`medias/`](medias) | production : Radarr, Sonarr, Prowlarr, qBittorrent… |
| [`dev/`](dev/compose.yml) | dev, valeurs factices ([`dev.env`](dev/dev.env)) |
| [`vps/`](vps/README.md) | **configurer le serveur**, vierge ou en service |
| [`ci/`](ci/Dockerfile) | image des jobs de CI |
| [`../plbls.env`](../plbls.env) | valeurs non secrètes de production, copiées dans chaque image |
| [`../variables.toml`](../variables.toml) | **liste de toutes les variables** : rôle, services, secret ou non |
| [`.env.example`](.env.example), `<famille>/.env.example` | secrets, en références Vault, et valeurs propres au serveur |

## Dev

```sh
just dev-up      # PostgreSQL :5432, Redis :6379, Keycloak :8180, e-mails :8025, écho :8081, LiveKit :7880
just <projet>-dev-run
just dev-down    # efface tout
```

Tests : `TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres` et `TEST_REDIS_URL=redis://localhost:6379`.

Valhalla est à part, car ses cartes prennent des heures : `just escale-valhalla-dev` les garde dans `.dev/valhalla`. Pour une seule région, vider ce dossier et donner `VALHALLA_TILE_URLS`.

## Production

```mermaid
flowchart TB
  I[Internet] --> X[Proxy]
  X -->|plbls.fr| W[web]
  X -->|api.plbls.fr/service| B[Backends]
  X -->|voice.plbls.fr| L[livekit]
  X -->|status.plbls.fr| V[vigie]
  TS[Tailscale] -->|taniere.plbls.fr| T[taniere]
  B & T & V --> P[(postgres-main)]
  B --> R[(redis)]
  B -->|stack média| M[Radarr, Sonarr, qBittorrent…]
  B -->|sans domaine| N[aegis, valhalla, photon, dictee, transcribe]
```

### Réseaux

| Réseau | Qui |
|---|---|
| `plbls-net` | `applis/`, `redis` et `keycloak` |
| `postgres-net` | `postgres`, `arr-postgres` et ceux qui y ont une base |
| `redis-net` | `redis`, `auth-gateway`, `aegis`, `estompe-api`, `entracte-api`, `escale-api`, `sablier-api` |
| `web` (proxy) | `auth-gateway`, `livekit` et `keycloak` |
| `medias-net` | la stack média, `entracte-api` et `regie-api` |
| `coolify` | `taniere`, pour joindre Coolify |
| `prive-net` | les interfaces privées des outils : Radarr, Sonarr, Prowlarr, qBittorrent |

Le [script du VPS](vps/README.md) les crée. Aucun service n'en attend un autre pour démarrer.

### Domaines et ports

- `api.plbls.fr/<service>`, chemin retiré avant de transmettre, vers le port 8080. Exception : `/taniere` vers 8081, pour les signalements.
- `aegis`, `valhalla`, `photon`, `dictee` et `transcribe` n'ont aucun domaine.
- Ports ouverts sur le VPS : `LIVEKIT_PORT_TCP`, et de `LIVEKIT_PORT_UDP_DEBUT` à `LIVEKIT_PORT_UDP_FIN`. `127.0.0.1:8103` pour l'agent de Sentinelle.
- `LIVEKIT_TURN_DOMAIN` sert les réseaux qui ne laissent passer que le web : enregistrement DNS vers le VPS, TLS terminé par Traefik.
- **Changer un domaine** : `DOMAINE` et les adresses de `plbls.env`. Les apps les lisent à la construction : `node scripts/estompe/tauri-adresses.mjs --apply`.

### Services lourds

| Service | Premier démarrage | Ensuite |
|---|---|---|
| `valhalla` | 1 à 3 h, 10 à 16 Go de mémoire, 10 Go de disque | se reconstruit la nuit ([détail](../docs/escale/README.md#valhalla)) |
| `photon` | 5 Go téléchargés, 7 sur le disque | se met à jour tous les 30 jours, avec 20 Go libres ; `PHOTON_MISE_A_JOUR=SEQUENTIAL` si le disque est juste |

En attendant, Escale répond 502 pour ce qui en dépend.

Reconstruire la carte à la main : supprimer l'ancien PBF du volume, `VALHALLA_FORCE_REBUILD=True`, redéployer, puis **remettre `False`**.

### Stack média

```mermaid
flowchart LR
  P[prowlarr] --> R[radarr] & S[sonarr]
  R & S --> Q[qbittorrent]
  R & S --> D[(arr-postgres)]
  C[recyclarr] -->|profils| R & S
  X[cross-seed] --> P & Q
  Q -->|tout son trafic| G[gluetun, VPN] --> I[Internet]
```

- `qbittorrent.yml` réunit gluetun, qBittorrent et cross-seed : qBittorrent n'a pas d'autre réseau que celui du VPN. Les autres l'appellent toujours `qbittorrent:8080`.
- Radarr, Sonarr et qBittorrent voient `MEDIAS_DOSSIER` au même endroit, `/data`. Deux montages séparés empêcheraient les liens physiques et doubleraient la place prise.
- Une version ne redescend pas : Radarr, Sonarr et Prowlarr font évoluer leur base au démarrage.
- `arr-postgres` neuf : créer les comptes `radarr` et `sonarr`, et leurs bases `-main` et `-log`, avant de les démarrer.
- Réglages de Recyclarr et de cross-seed : [`recyclarr.yml`](medias/recyclarr/recyclarr.yml) et [`config.cjs`](medias/cross-seed/config.cjs), dans leur image. Au démarrage, elle les remet dans `/config`. Aucun fichier à poser sur le serveur, `CROSS_SEED_DOSSIER` ne garde que la base.

### Redis

Deux utilisateurs : le compte commun (`REDIS_PASSWORD`), et `sablier` (`SABLIER_REDIS_PASSWORD`), limité à la file de statistiques `sablier:*`. Aucun autre service n'écrit sous ce préfixe.

### Variables

```mermaid
flowchart LR
  A[config/default.toml<br>security et aegis] -->|remplacé par| B[plbls.env, dans l'image]
  B -->|remplacé par| C[Variables de la ressource, dans Coolify]
  V[(Vault)] -->|secrets, au déploiement| C
```

- **Pas de valeur de secours** : une variable absente ou invalide arrête le service, qui la nomme.
- Une variable vide garde la valeur de `plbls.env`. Exception : `RUST_LOG`, qui vide coupe les journaux.
- Les backends Rust et `web` reçoivent tout le `.env` de leur ressource. N'y mettre que leurs variables. `livekit`, `valhalla`, `photon`, `socle/` et `medias/` ne reçoivent que celles citées dans leur compose.
- Un secret s'écrit `${{vault.plbls.<secret>:<CLE>}}`, avec un secret `commun` et un par projet. Un champ absent fait échouer le déploiement.
- Pas de `$` dans un secret. `openssl rand -hex 32` convient.
- Changer un secret : dans Vault, puis redéployer les services qui le lisent.
- `livekit` ne contient pas `plbls.env` : y recopier `LIVEKIT_API_KEY` et `VOICE_MAX_PARTICIPANTS`.

**Ajouter une variable**

1. Un nom que nul autre service n'utilise pour autre chose, sans jamais donner deux noms à la même adresse.
2. Valeur non secrète : `plbls.env` et `dev.env`. Secret, ou valeur propre au serveur : `<famille>/.env.example`, et Vault pour un secret.
3. Sa fiche dans `variables.toml` : `role`, `services`, et au besoin `secret`, `facultative`, `externe`, `perte`, `si_changee`, `rotation_jours`.
4. Pour un service qui n'est ni un backend Rust ni `web` : l'ajouter à son compose.

`scripts/check-variables.mjs` refuse une variable absente, en trop ou mal attribuée.

### Journaux

Une ligne JSON par évènement (`api/commun/src/journal.rs`), filtrée par `RUST_LOG`.

| Champ | Sens |
|---|---|
| `timestamp`, `level`, `source`, `target`, `message` | quand, gravité, service, module, texte |
| `request_id` | commun aux lignes d'une même requête |
| `method`, `path`, `route`, `status`, `duration_ms` | la requête |
| `ip`, `agent`, `user` | qui |

`ERROR` pour un 5xx, `WARN` pour 401, 403 et 429. **Jamais écrits** : paramètres, corps, cookies, jetons. Docker garde 5 fichiers de 20 Mo par service. Tout part aussi à [Sentinelle](../docs/sentinelle/README.md).

### Protection des conteneurs

`no-new-privileges` partout, `cap_drop: [ALL]` pour `applis/`, sauf `transcribe`, `valhalla` et `photon`, qui préparent leur volume en root. `read_only` pour les backends, sauf `entracte-api`, qui écrit ses transcodages. Images tierces épinglées par empreinte, mises à jour par Renovate.

### Volumes

Ils prennent le nom du projet Compose (`docker volume ls`). Exceptions : `valhalla-data`, partagé avec `escale-api`, garde ce nom, ou celui de `VALHALLA_VOLUME` ; Redis et les outils médias reprennent un volume existant (`REDIS_VOLUME`, `MEDIAS_VOLUMES`), et refusent de démarrer s'il manque.

```sh
docker run --rm -v <ancien>:/de -v <nouveau>:/vers alpine cp -a /de/. /vers/
```

### Retour arrière

```mermaid
flowchart LR
  A[Panne après une livraison] --> B[Remettre le *_TAG précédent, redéployer]
  B --> C{Données abîmées ?}
  C -->|oui| D[Restaurer la sauvegarde]
  C -->|non| E[Fini]
```

- Fixer chaque `*_TAG` sur une version plutôt que `latest`. Trois versions restent disponibles.
- Une ancienne version démarre sur une base plus récente **si les migrations n'ont fait qu'ajouter**. Une suppression se livre donc dans une version d'après.
- Les apps Windows et Android ne reviennent pas en arrière : livrer un correctif. `minVersion` d'`api/estompe/core/updates.json` peut bloquer les versions touchées.
- Restauration : [`BACKUP.md`](../docs/estompe/BACKUP.md).
