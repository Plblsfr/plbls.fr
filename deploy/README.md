# Déploiement

Un compose de dev pour tout le monorepo, un compose de production par service, une configuration non secrète commune et un `.env.example` de secrets par projet.

| Fichier | Rôle |
|---|---|
| [`docker-compose.dev.yml`](docker-compose.dev.yml) | dépendances de dev de tous les projets, éphémères |
| [`dev.env`](dev.env) | variables des backends en dev (valeurs factices) |
| `<projet>/docker-compose.<service>.yml` | production, un fichier par service |
| [`../plbls.env`](../plbls.env) | valeurs non secrètes de production de tous les services, copiées dans chaque image au build (`/etc/plbls.env`) |
| [`.env.example`](.env.example) | début des variables d'environnement de la stack : tags d'images, réseau de la stack média, secrets communs |
| `<projet>/.env.example` | suite de l'onglet, secrets d'un projet en références Vault : [`security`](security/.env.example), [`aegis`](aegis/.env.example), [`estompe`](estompe/.env.example), [`entracte`](entracte/.env.example), [`regie`](regie/.env.example), [`sablier`](sablier/.env.example), [`tirelire`](tirelire/.env.example), [`griffon`](griffon/.env.example), [`pellicule`](pellicule/.env.example), [`vigie`](vigie/.env.example), [`grenier`](grenier/.env.example), [`sentinelle`](sentinelle/.env.example), [`taniere`](taniere/.env.example) |

Keycloak, le PostgreSQL partagé, la stack média et Vault sont dans le dépôt privé `plbls.fr-infra`.

## Dev

```sh
just dev-up      # Postgres :5432, Redis :6379, Keycloak :8180, Mailpit :8025 (SMTP :1025), écho :8081, LiveKit :7880
just dev-down
```

Postgres (`postgres`/`postgres`) crée au démarrage une base par backend (`aegis`, `entracte`, `estompe`, `sablier`, `tirelire`, `griffon`, `escale`, `pellicule`, `vigie`, `grenier`, `sentinelle`, `taniere`) ; les tests utilisent
`TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres` et `TEST_REDIS_URL=redis://localhost:6379`.
Les backends tournent en local avec `deploy/dev.env` (`just aegis-dev-run`, `just entracte-dev-run`, `just regie-dev-run`, `just sablier-dev-run`, `just tirelire-dev-run`, `just griffon-dev-run`, `just escale-dev-run`, `just pellicule-dev-run`, `just vigie-dev-run`, `just grenier-dev-run`, `just sentinelle-dev-run`, `just taniere-dev-run`, `just security-dev start`).
Rien n'est conservé : `just dev-down` efface tout, le realm Keycloak de [`security/keycloak`](security/keycloak) est réimporté au démarrage.

Seule exception, Valhalla (routage des voyages d'Escale), hors de `dev-up` (profil `escale`) : `just escale-valhalla-dev` le lance sur
`127.0.0.1:8002` (`ESCALE_VALHALLA_URL` de `dev.env`) et garde ses tuiles dans `.dev/valhalla`, ignoré par git, car les reconstruire coûte des heures.
La France par défaut ; une région Geofabrik plus petite par `VALHALLA_TILE_URLS` (ex. `https://download.geofabrik.de/europe/france/bretagne-latest.osm.pbf`),
après avoir vidé `.dev/valhalla` (fichiers écrits par root dans le conteneur). `just dev-down` ne l'arrête pas :
`docker compose -f deploy/docker-compose.dev.yml --profile escale down`.

## Production

Chaque service a son compose autonome, `<projet>/docker-compose.<service>.yml`, déployé comme une ressource à part (Coolify), à partir des images publiées :
[`auth-gateway`](security/docker-compose.auth-gateway.yml), [`redis`](redis/docker-compose.redis.yml), [`aegis`](aegis/docker-compose.aegis.yml),
[`entracte-api`](entracte/docker-compose.entracte-api.yml), [`sablier-api`](sablier/docker-compose.sablier-api.yml), [`tirelire-api`](tirelire/docker-compose.tirelire-api.yml),
[`griffon-api`](griffon/docker-compose.griffon-api.yml), [`escale-api`](escale/docker-compose.escale-api.yml), [`pellicule-api`](pellicule/docker-compose.pellicule-api.yml),
[`vigie`](vigie/docker-compose.vigie.yml), [`grenier-api`](grenier/docker-compose.grenier-api.yml), [`sentinelle-api`](sentinelle/docker-compose.sentinelle-api.yml), [`taniere`](taniere/docker-compose.taniere.yml), [`regie-api`](regie/docker-compose.regie-api.yml), [`web`](web/docker-compose.web.yml),
[`estompe-api`](estompe/docker-compose.estompe-api.yml), [`dictee`](estompe/docker-compose.dictee.yml), [`transcribe`](estompe/docker-compose.transcribe.yml),
[`valhalla`](escale/docker-compose.valhalla.yml), [`photon`](escale/docker-compose.photon.yml), [`livekit`](estompe/docker-compose.livekit.yml), [`cdn`](cdn/docker-compose.cdn.yml).
Dans ces documents, « les variables de la stack » sont les variables d'environnement de la ressource du service concerné.

Les services se joignent par leur nom sur le réseau externe `plbls-net`, à créer une fois (`docker network create plbls-net`). `aegis`, `entracte-api`, `sablier-api`, `tirelire-api`, `griffon-api`, `escale-api`, `pellicule-api`, `vigie`, `grenier-api`, `sentinelle-api`, `taniere` et `estompe-api` rejoignent
aussi `postgres-net` (PostgreSQL partagé, `postgres-main`, une base par service), `auth-gateway` et `livekit` le réseau du reverse proxy (`PROXY_NETWORK`, où est aussi Keycloak),
`entracte-api` et `regie-api` celui de la stack média (`MEDIAS_NETWORK` : Radarr, Sonarr, Lidarr, Prowlarr, qBittorrent ; obligatoire, le déploiement échoue sans lui plutôt que de joindre
le réseau du reverse proxy). Le Redis partagé (`redis` : sessions du gateway, cache et invalidations d'aegis, persistance AOF dans `redis-data`) exige `REDIS_PASSWORD` (`requirepass`) ; il est joint par `auth-gateway`, `aegis`, `estompe-api`, `entracte-api`, `escale-api` et `sablier-api`.
Il porte aussi la file d'évènements des statistiques (Redis Stream `sablier:evenements`), sous un second utilisateur, `sablier`, créé par la
ligne de commande du service (`--user`, mot de passe `SABLIER_REDIS_PASSWORD`) : son ACL ne lui laisse que les clés `sablier:*` et les
commandes de la file (`XADD`, `XREADGROUP`, `XACK`, `XGROUP CREATE`, connexion). Le préfixe `sablier:` est réservé à cette file : aucun
autre service n'y écrit. `entracte-api`, `estompe-api` et `escale-api` y publient, `sablier-api` la consomme ; aucun n'attend Redis pour
démarrer ni ne tombe s'il est arrêté (évènements abandonnés à l'émission, consommation reprise au retour).
Aucun service n'en attend un autre au démarrage (`restart: unless-stopped` relance celui qui échoue).
`entracte-api` monte `ENTRACTE_MEDIAS` en lecture seule et garde ses transcodages dans le volume `entracte-transcodage`.
`regie-api` n'a pas de base : il monte `REGIE_DEPOTS` en écriture, sous le groupe `REGIE_GID`.
`dictee` (dictée vocale, moteur et modèle dans l'image) n'est joint que par `estompe-api` ; voir [`dictee.md`](../docs/estompe/dictee.md).
Les sauvegardes de `postgres-main` sont faites hors de ce dépôt.

`valhalla` (routage des voyages d'Escale, image `valhalla-scripted`) n'est joint que par `escale-api` (`ESCALE_VALHALLA_URL=http://valhalla:8002`,
`plbls.env`) et n'a pas de domaine. Au premier démarrage, il télécharge le PBF de `VALHALLA_TILE_URLS` (France de Geofabrik par défaut)
dans le volume `valhalla-data`, puis construit les tuiles, les bases des limites administratives et des fuseaux horaires : 1 à 3 h,
10 à 16 Go de RAM, environ 10 Go de disque. Le healthcheck (`/status`) laisse 6 h de démarrage. `escale-api` ne l'attend pas : le calcul
d'itinéraire répond 502 tant qu'il n'est pas prêt. `escale-api` monte ce volume en lecture seule pour donner les tuiles à Virage. `VALHALLA_THREADS` (2 par défaut) fixe les fils du serveur et du build.
Rafraîchir les données : `VALHALLA_RECONSTRUCTION_JOURS` (30 par défaut, 0 : jamais) reconstruit la carte à côté de l'ancienne, la nuit, dès qu'elle a cet âge
([détail](../docs/escale/README.md#valhalla)). À la main, sans itinéraire pendant le build : supprimer l'ancien PBF du volume (sinon il est réutilisé), mettre `VALHALLA_FORCE_REBUILD=True` dans l'onglet
Environment, redéployer, attendre la fin du build, puis remettre `False` (sinon chaque redémarrage reconstruit tout).

`photon` (recherche de magasins de Virage, image non officielle `photon-docker`) n'est joint que par `escale-api` (`ESCALE_PHOTON_URL=http://photon:2322`, `plbls.env`) et n'a pas de domaine.
Au premier démarrage, il télécharge l'index de la France publié par GraphHopper (5,2 Go téléchargés, 7 Go décompressés en décembre 2026) dans le volume `photon-data`. `escale-api` ne l'attend pas :
`GET /recherche` répond 502 tant qu'il n'est pas prêt. Il se met à jour seul tous les 30 jours, sans coupure (`PHOTON_MISE_A_JOUR=PARALLEL`), ce qui demande environ 20 Go le temps de l'échange ; sur un disque juste, `SEQUENTIAL` efface l'ancien index d'abord et
coupe la recherche de magasins pendant ce temps. `PHOTON_MEMOIRE` (`1g`) limite la mémoire de Java ; le service en occupe alors environ 1 Go.

### Variables

Trois sources, de la moins prioritaire à la plus prioritaire :

1. **Défauts du code** (`config/default.toml` de security et aegis ; valeurs par défaut des autres).
2. **[`plbls.env`](../plbls.env)** (racine du dépôt) : toutes les valeurs non secrètes de production, copiées dans chaque image au build
   (`/etc/plbls.env`, autre chemin par `PLBLS_ENV`). Format `CLE=valeur`, sans guillemets ni interpolation. Changer une valeur = une PR,
   puis les images reconstruites par la CI. `web` en lit `API_URL`, `GATEWAY_URL`, `VOICE_URL`, `KEYCLOAK_ISSUER`,
   `ENTRACTE_PUBLIC_URL`, `SABLIER_PUBLIC_URL`, `TIRELIRE_PUBLIC_URL`, `GRIFFON_PUBLIC_URL`, `PELLICULE_PUBLIC_URL`, `ESCALE_PUBLIC_URL` et `TANIERE_PUBLIC_URL` au démarrage.
3. **Environnement du conteneur** : les variables de la ressource du service, que l'outil de déploiement écrit dans `.env` à côté du compose à chaque
   déploiement. Les backends Rust et `web` chargent ce fichier en entier (`env_file: .env`) : une variable ajoutée à la ressource arrive au service sans
   toucher au compose et l'emporte sur `plbls.env` (ex. `RUST_LOG=debug`, que tracing ne lit que là). Ne mettre dans une ressource que les
   variables de son service (tableau ci-dessous) : tout ce qu'elle contient lui est donné. Une variable inutilisée se supprime au lieu de rester vide : vide, elle remplace la valeur
   de `plbls.env` (sauf pour `web`). Les autres services demandent des noms ou des valeurs composés, et gardent l'interpolation (`${VAR}` dans `environment:` ou `command:`, `${VAR:?}` si obligatoire) :
   `redis` `REDIS_PASSWORD` et `SABLIER_REDIS_PASSWORD`, `livekit` `LIVEKIT_API_SECRET` et `LIVEKIT_TURN_DOMAIN` (facultative),
   `valhalla` `VALHALLA_TILE_URLS`, `VALHALLA_FORCE_REBUILD`, `VALHALLA_THREADS` et `VALHALLA_RECONSTRUCTION_JOURS` (facultatives, défauts dans le compose), `photon` `PHOTON_REGION`, `PHOTON_MISE_A_JOUR` et `PHOTON_MEMOIRE` (de même) ; `transcribe` et
   `cdn` n'en reçoivent aucune.

| Service | Variables à mettre dans sa ressource |
|---|---|
| `aegis` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `REDIS_PASSWORD`, `GATEWAY_IDENTITE_SECRET`, `GATEWAY_INTERNE_TOKEN`, `AEGIS_TOKEN_ENTRACTE`, `AEGIS_TOKEN_ESCALE`, `AEGIS_TOKEN_ESTOMPE`, `AEGIS_TOKEN_GRIFFON`, `AEGIS_TOKEN_PELLICULE`, `AEGIS_TOKEN_SABLIER`, `AEGIS_TOKEN_TIRELIRE`, `AEGIS_TOKEN_VIRAGE` |
| `entracte-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `SABLIER_REDIS_PASSWORD`, `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `FCM_SERVICE_ACCOUNT`, `AEGIS_TOKEN_ENTRACTE`, `ENTRACTE_STREAM_SECRET`, `ENTRACTE_SERVICE_TOKEN`, `ENTRACTE_WEBHOOK_TOKEN`, `ENTRACTE_RADARR_API_KEY`, `ENTRACTE_SONARR_API_KEY`, `ENTRACTE_TMDB_API_KEY` |
| `escale-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `SABLIER_REDIS_PASSWORD`, `AEGIS_TOKEN_ESCALE`, `AEGIS_TOKEN_VIRAGE`, `ESCALE_ESTOMPE_TOKEN` |
| `estompe-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `REDIS_PASSWORD`, `SABLIER_REDIS_PASSWORD`, `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY`, `FCM_SERVICE_ACCOUNT`, `AEGIS_TOKEN_ESTOMPE`, `TANIERE_TOKEN`, `LIVEKIT_API_SECRET`, `GIPHY_API_KEY`, `YOUTUBE_API_KEY`, `METRICS_TOKEN`, `ENTRACTE_SERVICE_TOKEN`, `SABLIER_ESTOMPE_TOKEN`, `ESCALE_ESTOMPE_TOKEN` |
| `grenier-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `TANIERE_TOKEN`, `GRENIER_NAS_TOKEN` |
| `griffon-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `AEGIS_TOKEN_GRIFFON`, `GRIFFON_CHIFFREMENT_CLE` |
| `pellicule-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `AEGIS_TOKEN_PELLICULE`, `PELLICULE_CHIFFREMENT_CLE`, `PELLICULE_S3_ENDPOINT`, `PELLICULE_S3_REGION`, `PELLICULE_S3_BUCKET`, `PELLICULE_S3_ACCESS_KEY`, `PELLICULE_S3_SECRET_KEY` |
| `regie-api` | `SENTINELLE_TOKEN`, `TANIERE_TOKEN`, `REGIE_RADARR_CLE`, `REGIE_SONARR_CLE`, `REGIE_LIDARR_CLE`, `REGIE_PROWLARR_CLE`, `REGIE_QBITTORRENT_CLE`, `REGIE_QBITTORRENT_MOT_DE_PASSE` |
| `sablier-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `SABLIER_REDIS_PASSWORD`, `AEGIS_TOKEN_SABLIER`, `TANIERE_TOKEN`, `SABLIER_ESTOMPE_TOKEN` |
| `auth-gateway` | `SENTINELLE_TOKEN`, `REDIS_PASSWORD`, `GATEWAY_IDENTITE_SECRET`, `GATEWAY_INTERNE_TOKEN`, `GATEWAY__OIDC__CLIENT_SECRET`, `GATEWAY__SMTP__URL`, `GATEWAY__SMTP__FROM` |
| `sentinelle-api` | `SENTINELLE_TOKEN`, `SENTINELLE_DATABASE_PASSWORD`, `SENTINELLE_ANALYSE_TOKEN`, `TANIERE_TOKEN` |
| `taniere` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `GATEWAY_INTERNE_TOKEN`, `TANIERE_TOKEN`, `COOLIFY_TOKEN`, `COOLIFY_URL` |
| `tirelire-api` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `AEGIS_TOKEN_TIRELIRE`, `TIRELIRE_ENABLEBANKING_APP_ID`, `TIRELIRE_ENABLEBANKING_KEY`, `TIRELIRE_CHIFFREMENT_CLE` |
| `vigie` | `SENTINELLE_TOKEN`, `DATABASE_PASSWORD`, `TANIERE_TOKEN` |

Les variables lues par le compose lui-même s'y ajoutent (`<SERVICE>_TAG`, `PROXY_NETWORK`, `MEDIAS_NETWORK`, `ENTRACTE_MEDIAS`, `REGIE_DEPOTS`, `REGIE_GID`, `VALHALLA_VOLUME`).
`COOLIFY_URL` (adresse de Coolify, pour Tanière) est à écrire dans la ressource : Coolify peut fournir sous ce nom l’adresse de la ressource elle-même.
`web` et `dictee` n'ont besoin d'aucune variable. Exemples et références Vault : [`.env.example`](.env.example) et le `.env.example` de chaque projet.

Variables communes, de même nom et de même sens partout :

| Variable | Source | Lue par |
|---|---|---|
| `DATABASE_URL`, `DATABASE_USER` / `DATABASE_PASSWORD` | `plbls.env` / Vault `secret/commun` | aegis, entracte, estompe, sablier, tirelire, griffon, escale, pellicule, vigie, grenier, taniere : chacun ajoute sa base (son nom) au serveur `DATABASE_URL` ; Sentinelle aussi, avec son propre compte (`SENTINELLE_DATABASE_USER`, `SENTINELLE_DATABASE_PASSWORD`) |
| `REDIS_URL` / `REDIS_PASSWORD` | `plbls.env` / Vault `secret/commun` | `redis` (mot de passe), auth-gateway, aegis, estompe (URL avec le mot de passe) |
| `SABLIER_REDIS_URL` / `SABLIER_REDIS_PASSWORD`, `SABLIER_FILE_MAX` | `plbls.env` / Vault `secret/commun` | file d'évènements des statistiques : `redis` (mot de passe de l'utilisateur ACL `sablier`), Sablier (lecture), Entracte, Estompe et Escale (émission) ; URL avec l'utilisateur, le mot de passe y est ajouté ; plafond de la file |
| `GATEWAY_URL`, `GATEWAY_INTERNE_URL` | `plbls.env` | gateway public (navigateurs) ; le même par le réseau Docker pour aegis, entracte, estompe, sablier, tirelire, griffon, escale, pellicule, taniere (aucun appel entre services ne sort du VPS) |
| `GATEWAY_IDENTITE_SECRET`, `GATEWAY_INTERNE_TOKEN` | Vault `secret/commun` | en-têtes d'identité signés (gateway, aegis) ; Bearer des routes `/internal/*` du gateway (gateway, aegis, Tanière) |
| `GATEWAY__SMTP__URL`, `GATEWAY__SMTP__FROM` | Vault `secret/security` (l'expéditeur est facultatif) | envoi du code de changement d'adresse e-mail (gateway) |
| `GATEWAY__PASSKEYS__RP_ID` | `plbls.env` | site des clés d'accès (gateway), le même que dans Keycloak ; vide : clés d'accès absentes de plbls.fr |
| `AEGIS_URL`, `AEGIS_REDIS_PREFIX` | `plbls.env` | aegis et ses clients |
| `TANIERE_ROLE` | `plbls.env` | rôle Keycloak des administrateurs (Tanière, aegis) |
| `TANIERE_TOKEN` | Vault `secret/commun` | Tanière (appel) et Estompe, Régie, Sablier, Vigie, Grenier, Sentinelle (administration) |
| `AEGIS_TOKEN_<APPLICATION>` | Vault `secret/<client>` | le client (son jeton) et aegis, qui accepte chaque variable du préfixe comme service `<nom>` en minuscules |
| `ENTRACTE_INTERNE_URL`, `ENTRACTE_SERVICE_TOKEN` | `plbls.env` / Vault `secret/entracte` | Entracte et le salon cinéma d'Estompe |
| `SABLIER_ESTOMPE_URL`, `SABLIER_ESTOMPE_TOKEN` | `plbls.env` / Vault `secret/sablier` | Sablier (appel) et Estompe (jeton attendu par `GET /internal/profile-visible`) : visibilité d'un profil avant de servir des statistiques partagées |
| `ESCALE_ESTOMPE_URL`, `ESCALE_ESTOMPE_TOKEN` | `plbls.env` / Vault `secret/escale` | Escale (appel) et Estompe (jeton attendu par `GET /internal/escale/partages/{message}`) : un voyage partagé dans un message est-il lisible par ce lecteur |
| `SENTINELLE_INTERNE_URL`, `SENTINELLE_TOKEN` | `plbls.env` / Vault `secret/commun` | tous les backends Rust sauf `dictee` (envoi de leurs journaux) et Sentinelle (réception) |
| `VAPID_*`, `FCM_SERVICE_ACCOUNT` | `plbls.env` / Vault `secret/commun` | notifications push d'Estompe et d'Entracte |

- **Secrets** : les exemples ne contiennent que des références `${{vault.plbls.<secret>:<CLE>}}`. L'outil de déploiement les résout au déploiement
  dans Vault (`plbls.fr-infra`, `infra/vault`) : fournisseur nommé `plbls` dans l’outil de déploiement, moteur KV v2 `secret`, un secret
  `secret/commun` pour les secrets communs et un `secret/<projet>` par projet ; le champ porte le nom de la variable. Une référence vers
  un champ absent fait échouer le déploiement : un secret facultatif inutilisé reste vide dans l'onglet.
- **Changer un secret** : le modifier dans Vault puis redéployer les services qui le lisent ; les conteneurs ne relisent pas leur environnement.
- **Noms** : une variable appartient à un seul projet, sauf les communes ci-dessus ; un jeton partagé par deux services n'a qu'un nom.
- **Valeurs** : pas de `$` dans un secret (Compose l'interpréterait dans `.env`) ; `openssl rand -hex 32` convient.

### Journaux

Chaque backend Rust écrit sur sa sortie standard une ligne JSON par évènement (`api/commun/src/journal.rs`), réglée par `RUST_LOG` :

| Champ | Sens |
|---|---|
| `timestamp`, `level`, `source`, `target`, `message` | date UTC, niveau, service, module et texte |
| `request_id` | commun à toutes les lignes d'une même requête |
| `method`, `path`, `route`, `status`, `duration_ms` | la requête et son résultat ; `route` est le motif (`/notes/{id}`), absent pour une adresse inconnue |
| `ip`, `agent`, `user` | origine et identifiant du compte (`service:<nom>` pour un appel entre services, chez aegis) |

Niveau d'une requête : `ERROR` pour un 5xx, `WARN` pour un 401, 403 ou 429, `INFO` sinon. Jamais écrits : les paramètres de requête (positions d'Escale), les corps, les cookies ;
les jetons, codes d'invitation et tuiles de carte du chemin sont masqués. Les sondes réussies (`/healthz`, `/readyz`) sont ignorées. Un plantage (`target` `panique`) est écrit de la même façon.
Estompe garde en plus le détail de ses échanges, corps courts compris (`api/estompe/README.md`).
Docker garde au plus 5 fichiers de 20 Mo par service (`logging` de chaque compose). Chaque service envoie aussi ses lignes à Sentinelle, sans le détail des échanges d'Estompe
([`docs/sentinelle`](../docs/sentinelle/README.md)).

Domaines : deux hôtes, `plbls.fr` pour le web (`web` 8080, qui sert aussi `/updates/` des apps) et `api.plbls.fr` pour les API, un chemin
par service retiré avant de transmettre (« strip path ») : `/security` (`auth-gateway`), `/estompe` (`estompe-api`), `/entracte`, `/regie`,
`/sablier`, `/tirelire`, `/griffon`, `/escale`, `/pellicule`, `/grenier`, `/sentinelle` (`<service>-api`), tous sur 8080. Restent sur leur propre domaine : `vigie` 8080 (`status.plbls.fr`, page d'état et son API), `taniere` 8080 (`taniere.plbls.fr`, administration), `livekit` 7880 (`voice.plbls.fr`) et `cdn` 8080 ;
aucun pour `aegis` (joint par le gateway) ni `valhalla` et `photon`, internes à la stack. Ports ouverts sur l'hôte : 7881/tcp et 50000-50100/udp (WebRTC de LiveKit), et 127.0.0.1:8103 (`sentinelle-api`, pour l'agent du VPS).
Changer un domaine : les variables de `plbls.env` (ou des variables de la stack pour le web et les backends, sans rebuild). Les apps Windows et Android les lisent au build :
URL du front (Vite), adresses de `native_fetch` (`build.rs` de `apps/estompe/crates/core`), CSP et adresse de mise à jour des `tauri.conf.json`, réécrites par
`node scripts/estompe/tauri-adresses.mjs --apply` (un test du front échoue tant qu'elles ne suivent pas `plbls.env`).
Relais TURN de LiveKit sur 443 pour les réseaux qui ne laissent passer que le web : un routeur TCP Traefik (étiquettes du service `livekit`, pas un domaine du reverse proxy)
termine le TLS de `turn.plbls.fr` (`LIVEKIT_TURN_DOMAIN`, facultative, défaut dans le compose) et transmet à `livekit:5349` (`turn.external_tls`) ; il faut un enregistrement DNS de ce domaine vers le VPS, aucun port de plus.

Durcissement : images tierces épinglées par `tag@sha256` (Renovate met les digests à jour). `web` et `cdn` sont construits
sur `nginxinc/nginx-unprivileged` (utilisateur 101, port 8080) ; le volume `cdn-data` doit appartenir à cet utilisateur
(`docker run --rm -v <projet>_cdn-data:/srv alpine chown -R 101:0 /srv`, une fois, pour un volume écrit par l'ancienne image).
Redis a un healthcheck. Tous les services ont
`no-new-privileges`. `cap_drop: [ALL]` sur ceux qui tournent sans root ou n'ont besoin d'aucune capacité (backends, nginx, LiveKit) ;
pas sur Redis (son entrypoint change de propriétaire puis d'utilisateur), `transcribe`, `valhalla` ni `photon` (root, leur entrypoint prépare leur volume).
`read_only` avec un `tmpfs` sur `/tmp` pour les backends distroless (`auth-gateway`, `aegis`, `estompe-api`, `dictee`) et pour `regie-api`, `sablier-api`, `tirelire-api`, `escale-api`, `vigie`, `grenier-api`, `sentinelle-api` et `taniere`, qui n'écrivent rien, et pour `griffon-api`, qui n'écrit que dans son volume `griffon-fichiers`, et pour `pellicule-api`, qui n'écrit que dans son volume `pellicule-envois` (fichiers reçus en attente de traitement ; les photos sont dans le stockage S3) ;
pas pour ce qui écrit ailleurs au démarrage (nginx, `entracte-api` et ffmpeg, Redis, LiveKit, `transcribe`, `valhalla`, `photon`).

### Ajouter une variable

La lire dans le code sous un nom qu'aucun autre projet n'utilise (ou un nom commun s'il en existe un). Valeur non secrète : l'écrire
dans [`plbls.env`](../plbls.env), sous la section du projet ; l'image la porte au prochain build. Secret : une référence Vault dans
`<projet>/.env.example` (valeur dans `secret/<projet>`, champ du nom de la variable), puis dans les variables de la stack.
Un backend Rust ou `web` la reçoit par `env_file: .env`, sans changer son compose : ajouter un secret au tableau de « Variables »
(`scripts/compose-variables.test.mjs` échoue sinon). Pour un autre service, ajouter `NOM: ${NOM}` (ou `${NOM:-défaut}`, `${NOM:?message}`) à sa section `environment`.

### Volumes

Les volumes prennent le nom du projet Compose que l'outil de déploiement passe à `docker compose -p` (`<projet>_redis-data`, `_estompe-data`…,
`docker volume ls` pour les noms). Seule exception : `valhalla-data`, partagé entre `valhalla` et `escale-api`, porte un nom fixe (`valhalla-data`,
ou `VALHALLA_VOLUME` pour garder un volume existant, à donner aux deux ressources).
Pour reprendre le contenu d'un autre volume : `docker run --rm -v <ancien>:/de -v <nouveau>:/vers alpine cp -a /de/. /vers/`.

### Retour arrière

Chaque tag `<composant>-vX.Y.Z` publie l'image `:X.Y.Z` en plus de `:latest` ; les trois dernières versions de chaque image
restent sur `ghcr.io`, la plus ancienne aussi en `:deprecated` (`scripts/ci-retention.mjs`). En production, fixer chaque `*_TAG` des variables de la stack sur `X.Y.Z` plutôt que
`latest` : la version qui tournait avant une livraison reste connue.

1. Remettre le `*_TAG` du service fautif sur la version précédente dans les variables de la stack, puis redéployer ce service.
2. Base de données : une version plus ancienne démarre sur une base migrée par une plus récente. Les backends ignorent les migrations
   qu'ils ne connaissent pas (`ignore_missing` de sqlx ; table `schema_migrations` d'Estompe). Cela ne vaut que pour des migrations
   additives : une colonne ou une table supprimée ou renommée casse l'ancienne version. Une migration destructive se livre donc dans
   une version qui suit celle qui a cessé d'utiliser ce qu'elle retire.
3. Données abîmées par la version fautive : restaurer la base depuis la sauvegarde de `postgres-main`
   (exemple pour Estompe : [`docs/estompe/BACKUP.md`](../docs/estompe/BACKUP.md)).

Les apps Windows et Android ne reviennent pas en arrière : le module de mise à jour de Tauri ne propose jamais une version plus ancienne
que celle installée. On livre une version corrigée (`estompe-app-vX.Y.Z` suivant), et `api/estompe/core/updates.json` (`minVersion`)
peut bloquer les clients touchés en attendant.
