# Migration vers Quai

Passage de la production de Dokploy (stack Compose, onglet Environment, secrets résolus depuis Vault), Portainer et Traefik à Quai et
`quai-proxy`, avec ce que Quai fait aujourd'hui. L'import automatique d'une stack Dokploy (issue #500) n'existe pas : la démarche est
manuelle, par l'API (`openapi.yaml`) ou la section Quai de l'app. Installation de Quai : [installation](installation.md) ;
fonctionnement : [README](README.md).

**Jamais répété.** Aucune étape n'a encore tourné sur le VPS : faire d'abord un inventaire complet, garder Dokploy et Traefik en place
jusqu'à la bascule du proxy, et corriger ce document à chaque écart.

## Ce qui change

| Avant | Avec Quai |
|---|---|
| stack Dokploy, [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) | un service Quai par service du compose (`POST /services`), même nom : alias réseau `<service>`, donc mêmes noms DNS ; conteneur `quai-<service>` |
| onglet Environment, `.env` écrit par Dokploy, `env_file: .env` | coffre : portée `commun` et une portée par service, héritages ; un service ne reçoit que ses entrées et les clés communes héritées |
| références `${{vault.plbls.…}}` résolues par Dokploy | valeurs saisies dans le coffre ; Quai ne lit pas Vault |
| redéploiement Dokploy (tags `*_TAG`) | `POST /services/{name}/deployments {"tag": …}`, bleu-vert ou recréation, historique et rollback |
| Traefik et les domaines de Dokploy | `quai-proxy` et ses routes (`POST /routes`), certificats ACME HTTP-01 |
| Portainer | vues de la section Quai (conteneurs, images, volumes, réseaux, réconciliation, journal d'audit) |

Les valeurs non secrètes ne bougent pas : `plbls.env` est dans chaque image (`/etc/plbls.env`).

## Écarts entre le compose et une définition Quai

Une définition (`Definition` de `openapi.yaml`) n'a que : image, tag, commande, `env`, volumes, réseaux, ports, healthcheck, stratégie,
politique de redémarrage, délais. Ce qui n'y entre pas :

- **Durcissement** : pas de `cap_drop`, `no-new-privileges`, `read_only` ni `tmpfs` ; les conteneurs de Quai tournent avec les réglages
  par défaut de Docker et l'utilisateur de l'image.
- **`user:`** : absent. `regie-api` (`65532:${REGIE_GID}`, écriture dans `REGIE_DEPOTS` par le groupe) tourne sous l'utilisateur de
  l'image ; vérifier les droits sur `REGIE_DEPOTS` avant de le basculer.
- **Interpolation dans `command`** : la commande est une liste littérale, stockée en clair dans la définition. Pour `redis`
  (`--requirepass` et le mot de passe de l'utilisateur `sablier`) : `REDIS_PASSWORD` et `SABLIER_REDIS_PASSWORD` en secrets de la portée
  `redis`, et une commande qui passe par le shell de l'image, par exemple
  `["sh", "-c", "exec redis-server --appendonly yes --requirepass \"$REDIS_PASSWORD\" --user sablier on \">$SABLIER_REDIS_PASSWORD\" '~sablier:*' resetchannels -@all +@connection +xadd +xreadgroup +xack '+xgroup|create'"]`.
  Pour `livekit`, `LIVEKIT_KEYS` (`estompe: <secret>`) est un secret de sa portée.
- **`configs:`** (fichier `livekit.yaml`) : une entrée non secrète injectée en fichier (`/run/secrets/<CLE>`, commande
  `["--config", "/run/secrets/<CLE>"]`), ou un fichier de l'hôte monté en lecture seule (volume à chemin absolu).
- **Plages de ports** : un port par entrée (`livekit` : 7881/tcp et 101 entrées UDP de 50000 à 50100) ; un service à port publié est en
  `recreation` (le bleu-vert interdit `ports`).
- **`depends_on`** : absent ; l'ordre de démarrage est celui des actions (redis, puis aegis, puis le reste).
- **Images privées** : Quai tire les images sans identifiants de registre. Si les images `ghcr.io/plblsfr/*` sont privées, le
  démarrage marche avec une image déjà présente sur l'hôte (tirée par `docker pull` après `docker login`), pas un déploiement (qui tire
  toujours).
- **Routes** : une route mène à un service de Quai (IP de son conteneur), jamais à un port de l'hôte ni à un conteneur que Quai ne gère
  pas. Tout domaine servi par Traefik doit donc être un service de Quai avant la bascule du proxy, y compris ceux des stacks de
  `plbls.fr-infra` (Keycloak `auth.plbls.fr`, stack média, Vault) ; et `quai-api.plbls.fr` (`QUAI_PUBLIC_URL`, qui doit mener à
  `127.0.0.1:7420`) n'a pas de route possible aujourd'hui : l'API se joint par un tunnel SSH.

## Accès à l'API pendant la migration

La section Quai de l'app suppose `quai-api.plbls.fr` ; en attendant, tunnel SSH et `curl` avec le cookie d'une session
d'administration d'Estompe (une requête modifiante avec cookie exige une `Origin` de `QUAI_ALLOWED_ORIGINS`) :

```sh
ssh -N -L 7420:127.0.0.1:7420 <vps> &                                  # sur le poste
Q=http://127.0.0.1:7420; C="Cookie: __Secure-plbls_sid=<valeur>"; O="Origin: https://estompe.plbls.fr"
curl -fsS -H "$C" "$Q/me"                                              # permissions read, operate, admin à true
curl -fsS -H "$C" -H "$O" -H 'Content-Type: application/json' -X POST "$Q/services" -d @aegis.json
```

`Authorization: Bearer <jeton d'accès>` remplace le cookie (sans contrainte d'`Origin`). L'authentification passe par le gateway
(`QUAI_GATEWAY_URL`, `https://security.plbls.fr`, donc par le proxy public) et les droits par aegis (`127.0.0.1:7421`) : si l'un des
deux tombe pendant la migration, l'API refuse tout (503 `aegis_unavailable`, 502 `gateway_unavailable`).

## Étapes

**1. Inventaire.** Depuis Dokploy et `docker` : services de la stack et tag de l'image de chacun (`docker ps --format '{{.Names}} {{.Image}}'`),
réseaux (`docker network ls` : `<projet>_default`, `<projet>_redis`, `postgres-net`, `dokploy-network`, `MEDIAS_NETWORK`), volumes
(`docker volume ls` : `<projet>_redis-data`, `_estompe-data`, `_cdn-data`, `_transcribe-models`, `_entracte-transcodage`, `_sillon-cache`),
domaines (onglet Domains : domaine, chemin, service, port), et le `.env` résolu que Dokploy écrit à côté du compose (dossier de
l'application sur le VPS ; il contient les secrets en clair : le copier en 0600, le supprimer à la fin). Même relevé pour les stacks de
`plbls.fr-infra` qui ont un domaine. Couper le déploiement automatique de la stack dans Dokploy, qui recréerait ses conteneurs.

**2. Installer Quai sans proxy** : [installation](installation.md), étapes 1 à 8. Quai tourne à côté de Dokploy : il compte les
conteneurs non étiquetés sans jamais les toucher.

**3. Coffre.** Ne pas coller l'onglet Environment tel quel : ses références `${{vault.…}}` sont `to_decide` et ignorées par défaut,
aucune valeur ne serait importée. Coller le `.env` résolu (`POST /vault/import/preview` puis `POST /vault/import`, ou « Coller un .env »
dans l'app) :

- portée `commun` : la partie de [`deploy/.env.example`](../../deploy/.env.example) (secrets communs) ;
- portée de chaque backend Rust (`auth-gateway`, `aegis`, `entracte-api`, `sillon-api`, `sablier-api`, `tirelire-api`, `regie-api`,
  `estompe-api`) : le `.env` entier, ce que lui donnait `env_file: .env`. Une valeur identique à la clé commune devient un héritage
  (décision `inherit` par défaut) ; décision `skip` pour les tags (`*_TAG`) et `MEDIAS_NETWORK`, qui ne servent qu'au compose ;
- `redis` (`REDIS_PASSWORD`, `SABLIER_REDIS_PASSWORD`, en héritage du commun) et `livekit` (`LIVEKIT_KEYS`) : leurs seules variables.

Seules les clés en `_KEY`, `_SECRET`, `_TOKEN`, `_PASSWORD`, `_PASS` sont détectées comme secrètes : relire l'aperçu et passer en secret
(`set_secret`) toute autre valeur venue de Vault (`DATABASE_USER`, `FCM_SERVICE_ACCOUNT`…). Appliquer le brouillon sans redéploiement
(aucun service ne tourne encore). Renommer ou retirer ensuite ce qu'un service ne lit pas se fait dans le coffre, à tête reposée.

**4. Services.** `POST /services` pour chacun, avec le tag en production, les volumes existants par leur nom (`<projet>_redis-data` :
Quai ne modifie ni ne supprime un volume qu'il n'a pas créé) et les réseaux existants (rejoints tels quels, pas recréés). Le premier
réseau sert à joindre le conteneur depuis l'hôte (proxy, sondes HTTP et TCP) : le réseau commun `<projet>_default`, jamais
`<projet>_redis` (`internal`). Stratégie `bleu-vert` pour les services HTTP sans état et sans port publié, `recreation` pour `redis`,
`livekit`, `aegis` (port publié) et ce qui écrit dans un volume. Un service déclaré est voulu arrêté : rien n'est créé dans Docker.
Exemple (`aegis.json`) :

```json
{"name": "aegis", "image": "ghcr.io/plblsfr/aegis", "tag": "<tag en production>", "strategy": "recreation",
 "networks": ["<projet>_default", "postgres-net", "<projet>_redis"],
 "ports": [{"host": 7422, "container": 8080}], "healthcheck": {"test": ["HTTP", "8080", "/health"]}}
```

**5. Routes.** `POST /routes` pour chaque domaine relevé (domaine, préfixe de chemin, service, port interne ; délais et taille de corps
si Traefik en avait d'autres). Le proxy n'étant pas démarré, la réponse dit `proxy_reloaded: false` : il lira les routes au démarrage.

**6. Services de Quai, à côté du compose.** Un service sans port de l'hôte et sans volume écrit peut tourner en double un moment : même
image, même configuration, l'alias `<service>` désigne les deux conteneurs. Le démarrer (`POST /services/{name}/start`), vérifier sa
santé (`GET /services/{name}`, `GET /reconciliation`) ; Traefik continue d'envoyer le trafic public au conteneur du compose, celui de
Quai n'en reçoit qu'à la bascule du proxy. Les autres (`redis`, `livekit`, et ceux qui écrivent dans un volume) se basculent pendant la
fenêtre de maintenance : `docker stop <conteneur du compose>` puis `POST /services/{name}/start`, coupure de quelques secondes ; un
service public basculé ainsi n'a plus de trafic public jusqu'à la bascule du proxy (Traefik ne connaît pas le conteneur de Quai).

aegis, dont Quai dépend : son service Quai publie d'abord `127.0.0.1:7422` (ci-dessus) et démarre à côté de celui du compose ;
`QUAI_AEGIS_URL=http://127.0.0.1:7422` dans `/etc/quai/quai.env`, `systemctl restart quai` ; `docker stop` de l'aegis du compose
(`7421` est libéré) ; `PUT /services/aegis` avec le port 7421 et un déploiement (`POST /services/aegis/deployments`, recréation : la
requête est autorisée avant l'arrêt de l'ancien conteneur) ; puis retirer `QUAI_AEGIS_URL` de `quai.env` (`plbls.env` remet 7421) et
`systemctl restart quai`.

**7. Bascule du proxy.** Prérequis : chaque route a une cible (`GET /routes` : `target` non nul), donc chaque service routé tourne dans
Quai, ceux de `plbls.fr-infra` compris. Puis, d'un trait :

1. arrêter Traefik : `docker ps` pour son nom (`dokploy-traefik` sur une installation Dokploy courante ; service Swarm selon la version :
   `docker service scale <service>=0`) ; `docker update --restart=no` sur un conteneur, pour qu'il ne revienne pas ;
2. `sudo systemctl enable --now quai-proxy.socket quai-proxy.service` ;
3. suivre `journalctl -u quai-proxy -f` : routes chargées, puis un certificat par domaine (ACME HTTP-01 sur le port 80). Tant que le
   certificat d'un domaine manque, HTTPS y échoue ; `security.plbls.fr` compris, et avec lui l'authentification de Quai ;
4. vérifier chaque domaine (`curl -sI https://<domaine>/`), puis arrêter les conteneurs du compose qui tournaient en double
   (`docker stop`). Ne pas supprimer la stack (`docker compose down`) tant que ses réseaux (`<projet>_default`, `<projet>_redis`) servent
   aux conteneurs de Quai.

**Retour arrière**, possible tant que les conteneurs du compose existent : arrêter les services de Quai qui écrivent dans un volume ou
publient un port (`POST /services/{name}/stop`, ou `docker stop quai-<service>` si l'API ne répond plus : Quai n'y verra qu'un écart
`stopped`) ; `docker start` des conteneurs du compose arrêtés (redis et aegis d'abord) ; `sudo systemctl disable --now quai-proxy.service quai-proxy.socket` ;
relancer Traefik (`docker start`, ou `scale` à 1, et remettre sa politique de redémarrage) ; arrêter enfin les autres services de Quai.
Quai peut rester installé sans proxy : il ne touche pas aux conteneurs non étiquetés (`QUAI_AEGIS_URL` à revoir si aegis repasse au compose).

**8. Après la bascule.** Portainer : une interface, rien à reprendre ; arrêter et supprimer son conteneur (garder son volume le temps
voulu). Dokploy : à retirer seulement une fois plus rien ne dépend de lui ni de son réseau `dokploy-network` (le gateway y joint
Keycloak : passer ce lien par un réseau de Quai, `POST /networks`, avant). Les changements de secrets passent désormais par le brouillon
du coffre (application avec redéploiement), et les mises à jour d'images par un déploiement de Quai ; Vault n'est plus lu au déploiement.
[`deploy/README.md`](../../deploy/README.md) et le compose décrivent encore Dokploy : les mettre à jour par une PR une fois la bascule faite.
