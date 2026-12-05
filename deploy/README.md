# Déploiement

Deux compose pour tout le monorepo, une configuration non secrète commune et un `.env.example` de secrets par projet.

| Fichier | Rôle |
|---|---|
| [`docker-compose.dev.yml`](docker-compose.dev.yml) | dépendances de dev de tous les projets, éphémères |
| [`dev.env`](dev.env) | variables des backends en dev (valeurs factices) |
| [`docker-compose.yml`](docker-compose.yml) | production de tous les services |
| [`../plbls.env`](../plbls.env) | valeurs non secrètes de production de tous les services, copiées dans chaque image au build (`/etc/plbls.env`) |
| [`.env.example`](.env.example) | début de l'onglet Environment de Dokploy : tags d'images, réseau de la stack média, secrets communs |
| `<projet>/.env.example` | suite de l'onglet, secrets d'un projet en références Vault : [`security`](security/.env.example), [`aegis`](aegis/.env.example), [`estompe`](estompe/.env.example), [`entracte`](entracte/.env.example), [`sillon`](sillon/.env.example), [`regie`](regie/.env.example), [`sablier`](sablier/.env.example), [`tirelire`](tirelire/.env.example), [`griffon`](griffon/.env.example), [`quai`](quai/.env.example) (hors compose : binaire sur l'hôte, secrets dans `/etc/quai/quai.env`, voir [installation](../docs/quai/installation.md)) |

Keycloak, le PostgreSQL partagé, la stack média et Vault sont dans le dépôt privé `plbls.fr-infra`.

## Dev

```sh
just dev-up      # Postgres :5432, Redis :6379, Keycloak :8180, Mailpit :8025 (SMTP :1025), écho :8081, LiveKit :7880
just dev-down
```

Postgres (`postgres`/`postgres`) crée au démarrage une base par backend (`aegis`, `entracte`, `estompe`, `sillon`, `sablier`, `tirelire`, `griffon`) ; les tests utilisent
`TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres` et `TEST_REDIS_URL=redis://localhost:6379`.
Les backends tournent en local avec `deploy/dev.env` (`just aegis-dev-run`, `just entracte-dev-run`, `just sillon-dev-run`, `just regie-dev-run`, `just sablier-dev-run`, `just tirelire-dev-run`, `just griffon-dev-run`, `just security-dev start`).
Rien n'est conservé : `just dev-down` efface tout, le realm Keycloak de [`security/keycloak`](security/keycloak) est réimporté au démarrage.

Seule exception, Valhalla (routage des voyages d'Estompe), hors de `dev-up` (profil `voyages`) : `just voyages-valhalla-dev` le lance sur
`127.0.0.1:8002` (`VOYAGES_VALHALLA_URL` de `dev.env`) et garde ses tuiles dans `.dev/valhalla`, ignoré par git, car les reconstruire coûte des heures.
La France par défaut ; une région Geofabrik plus petite par `VALHALLA_TILE_URLS` (ex. `https://download.geofabrik.de/europe/france/bretagne-latest.osm.pbf`),
après avoir vidé `.dev/valhalla` (fichiers écrits par root dans le conteneur). `just dev-down` ne l'arrête pas :
`docker compose -f deploy/docker-compose.dev.yml --profile voyages down`.

## Production

Une seule stack Dokploy (type Compose) avec [`docker-compose.yml`](docker-compose.yml) : `auth-gateway`, `redis`, `aegis`,
`entracte-api`, `sillon-api`, `sablier-api`, `tirelire-api`, `griffon-api`, `regie-api`, `estompe-web`, `estompe-api`, `transcribe`, `valhalla`, `livekit`, `cdn`.
Les services se joignent par leur nom sur le réseau de la stack ; `aegis`, `entracte-api`, `sillon-api`, `sablier-api`, `tirelire-api`, `griffon-api` et `estompe-api` rejoignent
aussi `postgres-net` (PostgreSQL partagé, `postgres-main`, une base par service), `auth-gateway` le réseau de Dokploy (Keycloak),
`entracte-api`, `sillon-api` et `regie-api` celui de la stack média (`MEDIAS_NETWORK` : Radarr, Sonarr, Lidarr, Prowlarr, qBittorrent ; obligatoire, le déploiement échoue sans lui plutôt que de joindre
`dokploy-network`). Le Redis partagé (`redis` : sessions du gateway, cache et invalidations d'aegis, persistance AOF dans `redis-data`) est
seul sur son réseau `internal: true`, joint par `auth-gateway`, `aegis`, `estompe-api`, `entracte-api`, `sillon-api` et `sablier-api`, et exige `REDIS_PASSWORD` (`requirepass`).
Il porte aussi la file d'évènements des statistiques (Redis Stream `sablier:evenements`), sous un second utilisateur, `sablier`, créé par la
ligne de commande du service (`--user`, mot de passe `SABLIER_REDIS_PASSWORD`) : son ACL ne lui laisse que les clés `sablier:*` et les
commandes de la file (`XADD`, `XREADGROUP`, `XACK`, `XGROUP CREATE`, connexion). Le préfixe `sablier:` est réservé à cette file : aucun
autre service n'y écrit. `entracte-api`, `sillon-api` et `estompe-api` y publient, `sablier-api` la consomme ; aucun n'attend Redis pour
démarrer ni ne tombe s'il est arrêté (évènements abandonnés à l'émission, consommation reprise au retour).
`entracte-api` monte `ENTRACTE_MEDIAS` en lecture seule et garde ses transcodages dans le volume `entracte-transcodage` ; `sillon-api` monte
`SILLON_MEDIAS` (musique) en lecture seule et garde ses fichiers transcodés dans le volume `sillon-cache`. `regie-api` n'a pas de base : il monte `REGIE_DEPOTS` en écriture, sous le groupe `REGIE_GID`.
Les sauvegardes de `postgres-main` sont faites hors de cette stack.

`valhalla` (routage des voyages d'Estompe, image `valhalla-scripted`) n'est joint que par `estompe-api` (`VOYAGES_VALHALLA_URL=http://valhalla:8002`,
`plbls.env`) et n'a pas de domaine. Au premier démarrage, il télécharge le PBF de `VALHALLA_TILE_URLS` (France de Geofabrik par défaut)
dans le volume `valhalla-data`, puis construit les tuiles, les bases des limites administratives et des fuseaux horaires : 1 à 3 h,
10 à 16 Go de RAM, environ 10 Go de disque. Le healthcheck (`/status`) laisse 6 h de démarrage. `estompe-api` ne l'attend pas : le calcul
d'itinéraire répond 502 tant qu'il n'est pas prêt. `VALHALLA_THREADS` (2 par défaut) fixe les fils du serveur et du build.
Rafraîchir les données : supprimer l'ancien PBF du volume (sinon il est réutilisé), mettre `VALHALLA_FORCE_REBUILD=True` dans l'onglet
Environment, redéployer, attendre la fin du build, puis remettre `False` (sinon chaque redémarrage reconstruit tout).

**Migration vers Quai** ([procédure](../docs/quai/migration.md)) : Quai (binaire de l'hôte, [installation](../docs/quai/installation.md))
reprend la stack service par service. Pendant la cohabitation, Dokploy et Traefik restent en place et tiennent 443 ; un service repris
tourne dans un conteneur `quai-<service>` (mêmes réseaux, volumes et alias), avec ses variables dans le coffre de Quai, et le conteneur
Dokploy reste arrêté pour un éventuel retour. La stack ne doit alors plus être redéployée dans Dokploy, qui recréerait ses conteneurs.
Ce document décrit Dokploy tant que la bascule de 443 n'est pas faite.

### Variables

Trois sources, de la moins prioritaire à la plus prioritaire :

1. **Défauts du code** (`config/default.toml` de security et aegis ; valeurs par défaut des autres).
2. **[`plbls.env`](../plbls.env)** (racine du dépôt) : toutes les valeurs non secrètes de production, copiées dans chaque image au build
   (`/etc/plbls.env`, autre chemin par `PLBLS_ENV`). Format `CLE=valeur`, sans guillemets ni interpolation. Changer une valeur = une PR,
   puis les images reconstruites par la CI. `estompe-web` en lit `API_URL`, `GATEWAY_URL`, `VOICE_URL`, `KEYCLOAK_ISSUER`,
   `ENTRACTE_PUBLIC_URL`, `SILLON_PUBLIC_URL`, `REGIE_PUBLIC_URL`, `QUAI_PUBLIC_URL`, `SABLIER_PUBLIC_URL`, `TIRELIRE_PUBLIC_URL` et `GRIFFON_PUBLIC_URL` au démarrage.
3. **Environnement du conteneur** : l'onglet Environment de la stack, qui contient [`.env.example`](.env.example) puis le `.env.example`
   de chaque projet, mis bout à bout. Dokploy l'écrit dans `.env` à côté du compose à chaque déploiement. Les backends Rust
   (`auth-gateway`, `aegis`, `entracte-api`, `sillon-api`, `sablier-api`, `tirelire-api`, `griffon-api`, `regie-api`, `estompe-api`) le chargent en entier (`env_file: .env`) ; les autres
   services ne reçoivent que ce qu'ils lisent, par interpolation (`${VAR}` dans `environment:` ou `command:`, `${VAR:?}` si obligatoire) :
   `redis` `REDIS_PASSWORD` et `SABLIER_REDIS_PASSWORD`, `livekit` `LIVEKIT_API_SECRET`, `estompe-web` ses URL publiques si l'onglet les redéfinit,
   `valhalla` `VALHALLA_TILE_URLS`, `VALHALLA_FORCE_REBUILD` et `VALHALLA_THREADS` (facultatives, défauts dans le compose) ; `transcribe` et
   `cdn` n'en reçoivent aucune. Une valeur de l'onglet l'emporte sur `plbls.env` (ex. `RUST_LOG=debug`, que tracing ne lit que là).

Variables communes, de même nom et de même sens partout :

| Variable | Source | Lue par |
|---|---|---|
| `DATABASE_URL`, `DATABASE_USER` / `DATABASE_PASSWORD` | `plbls.env` / Vault `secret/commun` | aegis, entracte, estompe, sillon, sablier, tirelire, griffon : chacun ajoute sa base (son nom) au serveur `DATABASE_URL` |
| `REDIS_URL` / `REDIS_PASSWORD` | `plbls.env` / Vault `secret/commun` | `redis` (mot de passe), auth-gateway, aegis, estompe (URL avec le mot de passe) |
| `SABLIER_REDIS_URL` / `SABLIER_REDIS_PASSWORD`, `SABLIER_FILE_MAX` | `plbls.env` / Vault `secret/commun` | file d'évènements des statistiques : `redis` (mot de passe de l'utilisateur ACL `sablier`), Sablier (lecture), Entracte, Sillon et Estompe (émission) ; URL avec l'utilisateur, le mot de passe y est ajouté ; plafond de la file |
| `GATEWAY_URL`, `GATEWAY_INTERNE_URL` | `plbls.env` | gateway public (navigateurs) ; le même par le réseau Docker pour aegis, entracte, estompe, sillon, regie, sablier, tirelire, griffon (aucun appel entre services ne sort du VPS) |
| `GATEWAY_IDENTITE_SECRET`, `GATEWAY_INTERNE_TOKEN` | Vault `secret/commun` | en-têtes d'identité signés (gateway, aegis) ; Bearer des routes `/internal/*` du gateway (gateway, aegis) |
| `AEGIS_URL`, `AEGIS_ADMIN_ROLE`, `AEGIS_REDIS_PREFIX` | `plbls.env` | aegis et ses clients |
| `AEGIS_TOKEN_<APPLICATION>` | Vault `secret/<client>` | le client (son jeton) et aegis, qui accepte chaque variable du préfixe comme service `<nom>` en minuscules |
| `ENTRACTE_INTERNE_URL`, `ENTRACTE_SERVICE_TOKEN` | `plbls.env` / Vault `secret/entracte` | Entracte et le salon cinéma d'Estompe |
| `SILLON_INTERNE_URL`, `SILLON_SERVICE_TOKEN` | `plbls.env` / Vault `secret/sillon` | Sillon et les cartes de liens Sillon d'Estompe |
| `SABLIER_ESTOMPE_URL`, `SABLIER_ESTOMPE_TOKEN` | `plbls.env` / Vault `secret/sablier` | Sablier (appel) et Estompe (jeton attendu par `GET /internal/profile-visible`) : visibilité d'un profil avant de servir des statistiques partagées |
| `QUAI_ESTOMPE_SERVICE`, `QUAI_ESTOMPE_PORT`, `QUAI_ESTOMPE_TOKEN` | `plbls.env` / Vault `secret/quai` | Quai (appel, par l'IP Docker du service) et Estompe (jeton attendu par `POST /internal/quai/notify`) : alertes de Quai poussées sur les appareils |
| `VAPID_*`, `FCM_SERVICE_ACCOUNT` | `plbls.env` / Vault `secret/commun` | notifications push d'Estompe et d'Entracte |

- **Secrets** : les exemples ne contiennent que des références `${{vault.plbls.<secret>:<CLE>}}`. Dokploy les résout au déploiement
  dans Vault (`plbls.fr-infra`, `infra/vault`) : fournisseur nommé `plbls` dans Settings › Secrets, moteur KV v2 `secret`, un secret
  `secret/commun` pour les secrets communs et un `secret/<projet>` par projet ; le champ porte le nom de la variable. Une référence vers
  un champ absent fait échouer le déploiement : un secret facultatif inutilisé reste vide dans l'onglet.
- **Changer un secret** : le modifier dans Vault puis redéployer la stack ; les conteneurs ne relisent pas leur environnement.
- **Noms** : une variable appartient à un seul projet, sauf les communes ci-dessus ; un jeton partagé par deux services n'a qu'un nom.
- **Valeurs** : pas de `$` dans un secret (Compose l'interpréterait dans `.env`) ; `openssl rand -hex 32` convient.

Domaines Dokploy : `auth-gateway` 8080 (security.plbls.fr), `aegis` 8080, `entracte-api` 8080, `sillon-api` 8080, `sablier-api` 8080 (sablier-api.plbls.fr), `tirelire-api` 8080 (tirelire-api.plbls.fr), `griffon-api` 8080 (griffon-api.plbls.fr), `regie-api` 8080, `estompe-web` 8080,
`estompe-api` 8080, `livekit` 7880, `cdn` 8080 ; aucun pour `valhalla`, interne à la stack. Ports ouverts sur l'hôte : 7881/tcp et 50000-50100/udp (WebRTC de LiveKit).
`aegis` est aussi publié sur `127.0.0.1:7421` (boucle locale seulement, jamais sur l'interface publique) : Quai, binaire de l'hôte hors du
réseau Docker, le joint par `QUAI_AEGIS_URL=http://127.0.0.1:7421` (`plbls.env`).

Durcissement : images tierces épinglées par `tag@sha256` (Dependabot met les digests à jour). `estompe-web` et `cdn` sont construits
sur `nginxinc/nginx-unprivileged` (utilisateur 101, port 8080) ; le volume `cdn-data` doit appartenir à cet utilisateur
(`docker run --rm -v <projet>_cdn-data:/srv alpine chown -R 101:0 /srv`, une fois, pour un volume écrit par l'ancienne image).
Redis a un healthcheck, et les clients qui en dépendent pour fonctionner (`auth-gateway`, `aegis`, `estompe-api`) attendent `service_healthy`. Tous les services ont
`no-new-privileges`. `cap_drop: [ALL]` sur ceux qui tournent sans root ou n'ont besoin d'aucune capacité (backends, nginx, LiveKit) ;
pas sur Redis (son entrypoint change de propriétaire puis d'utilisateur), `transcribe` ni `valhalla` (root, son entrypoint prépare `/custom_files`).
`read_only` avec un `tmpfs` sur `/tmp` pour les backends distroless (`auth-gateway`, `aegis`, `estompe-api`) et pour `regie-api`, `sablier-api` et `tirelire-api`, qui n'écrivent rien, et pour `griffon-api`, qui n'écrit que dans son volume `griffon-fichiers` ;
pas pour ce qui écrit ailleurs au démarrage (nginx, `entracte-api`, `sillon-api` et ffmpeg, Redis, LiveKit, `transcribe`, `valhalla`).

### Ajouter une variable

La lire dans le code sous un nom qu'aucun autre projet n'utilise (ou un nom commun s'il en existe un). Valeur non secrète : l'écrire
dans [`plbls.env`](../plbls.env), sous la section du projet ; l'image la porte au prochain build. Secret : une référence Vault dans
`<projet>/.env.example` (valeur dans `secret/<projet>`, champ du nom de la variable), puis dans l'onglet Environment de la stack.
Pour un backend Rust le compose ne change pas ; pour un autre service, ajouter `NOM: ${NOM}` (ou `${NOM:-défaut}`, `${NOM:?message}`)
à sa section `environment`.

### Volumes

Les volumes prennent le nom du projet Compose (`name: plbls`, ou le nom d'application que Dokploy passe à `docker compose -p`) :
`<projet>_redis-data`, `_estompe-data`, `_cdn-data`, `_transcribe-models`, `_entracte-transcodage`, `_valhalla-data` (`docker volume ls` pour les noms).
Pour reprendre le contenu d'un autre volume : `docker run --rm -v <ancien>:/de -v <nouveau>:/vers alpine cp -a /de/. /vers/`.
