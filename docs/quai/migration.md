# Migration vers Quai

Passage de la production de Dokploy (stack Compose [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml), onglet Environment,
secrets résolus depuis Vault), Portainer et Traefik à Quai et `quai-proxy`, service par service : import de la stack, application du
brouillon du coffre, reprise de chaque service (takeover), puis bascule de 443. Fonctionnement de l'import et de la reprise :
[README](README.md#import-depuis-dokploy) et [reprise](README.md#reprise-dun-service-compose) ; installation : [installation](installation.md).

**Jamais répété.** Aucune étape n'a encore tourné sur le VPS, et le comportement réel du moteur Docker de Quai (bollard) n'est vérifié
que par un cycle démarrer, arrêter, redémarrer : suivre chaque étape en vérifiant son résultat, garder Dokploy et Traefik en place
jusqu'à la bascule de 443, et corriger ce document à chaque écart.

## Ce qui change

| Avant | Avec Quai |
|---|---|
| stack Dokploy, conteneurs `<projet>-<service>-1` | un service Quai par service du compose, créé par l'import ; conteneur `quai-<service>`, alias réseau `<service>` (mêmes noms DNS) |
| onglet Environment, `.env` écrit par Dokploy, `env_file: .env` | coffre : portée `commun` et une portée par service, héritages ; un service ne reçoit que ses entrées et les clés communes héritées |
| références `${{vault.plbls.…}}` résolues par Dokploy à chaque déploiement | valeurs importées une fois dans le coffre (depuis le `.env` résolu ou l'environnement des conteneurs) ; Quai ne lit pas Vault |
| redéploiement Dokploy (tags `*_TAG`) | déploiement Quai d'un tag (bleu-vert ou recréation, historique, retour arrière) |
| Traefik et les domaines de Dokploy (labels des conteneurs) | `quai-proxy` et ses routes, créées par l'import depuis les labels Traefik ; certificats ACME HTTP-01, ou DNS-01 par Cloudflare ([DNS](README.md#dns)) |
| volumes et réseaux de la stack | les mêmes, adoptés par Quai à l'import (jamais recréés, suppression refusée) |
| Portainer | section Quai de l'app, API (`openapi.yaml`) |

Les valeurs non secrètes ne bougent pas : `plbls.env` est dans chaque image (`/etc/plbls.env`).

## Limites actuelles

- **Images privées** : la reprise ne tire pas une image déjà présente sur l'hôte (`image:tag` de la définition) : les images que Dokploy
  a tirées suffisent tant que le tag importé est celui qui tourne (valeur des `*_TAG` du `.env`, sinon `latest`). Sinon, et pour tout
  déploiement d'un autre tag, Quai tire avec le jeton du registre pour une image `ghcr.io/…` ([Registre](README.md#registre)) : connecter
  le registre avant de reprendre un service dont l'image est privée et absente de l'hôte.
- **Digest non repris** : `redis:8-alpine@sha256:…` devient `redis`, tag `8-alpine`. L'image tirée par digest n'a pas forcément ce tag
  sur l'hôte : la reprise tire alors le `8-alpine` du moment, qui peut être plus récent que le digest épinglé. Le vérifier
  (`docker image ls redis`) ou faire `docker pull redis:8-alpine` avant, en connaissance de cause.
- **Routes** : une route mène à un service de Quai (IP de son conteneur), jamais à un port de l'hôte ni à un conteneur non géré. Tout
  domaine servi par Traefik doit donc être un service de Quai avant la bascule de 443, ceux de `plbls.fr-infra` compris (Keycloak
  `auth.plbls.fr`, stack média, Vault : leur import et leur reprise relèvent de #502). `quai-api.plbls.fr` (`QUAI_PUBLIC_URL`, l'API de
  Quai sur `127.0.0.1:7420`) n'a pas de route possible : après la bascule, l'API se joint par un tunnel SSH, et la section Quai de l'app
  n'y accède plus.
- **Trafic public pendant la cohabitation** : Traefik route d'après les labels des conteneurs de Dokploy. Un conteneur de Quai n'en a
  pas : un service public repris ne reçoit plus de trafic public jusqu'à la bascule de 443. D'où l'ordre ci-dessous (services internes
  d'abord, services publics dans la fenêtre de la bascule).

## Accès à l'API

La section Quai de l'app (écran « Import depuis Dokploy », fiches des services) suppose que `quai-api.plbls.fr` mène à
`127.0.0.1:7420` : tant que Traefik tient 443, c'est une route de Traefik vers l'hôte (`plbls.fr-infra`). Sans elle, tunnel SSH et
`curl` avec le cookie d'une session d'administration d'Estompe (une requête modifiante avec cookie exige une `Origin` de
`QUAI_ALLOWED_ORIGINS`), ou `Authorization: Bearer <jeton d'accès>` sans contrainte d'`Origin` :

```sh
ssh -N -L 7420:127.0.0.1:7420 <vps> &                                  # sur le poste
Q=http://127.0.0.1:7420; C="Cookie: __Secure-plbls_sid=<valeur>"; O="Origin: https://estompe.plbls.fr"; J='Content-Type: application/json'
curl -fsS -H "$C" "$Q/me"                                              # permissions read, operate, admin à true
```

Quai dépend de deux services de la stack : l'authentification passe par le gateway (`QUAI_GATEWAY_URL`, `https://security.plbls.fr`,
donc par le proxy public) et les droits par aegis (`QUAI_AEGIS_URL`, `127.0.0.1:7421`, le port qu'aegis publie). Si l'un des deux ne
répond plus, l'API refuse tout (502 `gateway_unavailable`, 503 `aegis_unavailable`) ; une identité et des droits déjà vérifiés restent
valables 30 s. Une opération lancée (reprise en cours) continue sans eux.

## 1. Préparer

1. **Installer Quai sans proxy** : [installation](installation.md), étapes 1 à 8 (pas l'étape 9). Quai tourne à côté de Dokploy et ne
   touche aucun conteneur qu'il n'a pas créé, hors reprise explicite d'un service. `GET /reconciliation` compte les conteneurs de
   l'hôte (`ignored_containers`).
2. **Relever le projet Compose** des conteneurs de Dokploy, qui n'est pas forcément le `name: plbls` du compose (Dokploy passe son nom
   d'application à `docker compose -p`) :

   ```sh
   docker ps --format '{{.Names}}\t{{.Label "com.docker.compose.project"}}\t{{.Label "com.docker.compose.service"}}'
   docker inspect --format '{{index .Config.Labels "com.docker.compose.project"}}' <conteneur>
   ```

   Ce projet préfixe les volumes et réseaux internes (`<projet>_redis-data`, `<projet>_redis`) et sert à reconnaître les conteneurs
   d'origine : c'est la valeur du champ « Projet Compose » de l'import.
3. **Copier le `.env` résolu** que Dokploy écrit à côté du compose (dossier de l'application sur le VPS, sous `/etc/dokploy/compose/`
   sur une installation courante) : il contient les secrets en clair, le garder en 0600 et le supprimer à la fin. L'onglet Environment ne
   convient pas : ses références `${{vault.…}}` n'ont pas de valeur. Sans ce fichier, l'import prend les valeurs dans l'environnement des
   conteneurs en cours.
4. **Couper le déploiement automatique** de la stack dans Dokploy, et ne plus la redéployer jusqu'à la fin : un redéploiement recrée et
   démarre les conteneurs d'origine, à côté de ceux que Quai a repris (deux redis sur le même volume, port 7421 disputé).
5. **Inventaire des stacks de `plbls.fr-infra`** qui ont un domaine (Keycloak, stack média, Vault) : elles bloquent la bascule de 443
   tant qu'elles ne sont pas reprises (#502).
6. **Configurer les sauvegardes** ([Sauvegardes](README.md#sauvegardes), écran Backups) : destination S3, copie de la clé de backup
   gardée à part, une cible `etat` et une cible `volumes` avec les volumes de la stack (`<projet>_redis-data`, `<projet>_estompe-data`,
   `<projet>_cdn-data`…) ; un volume se désigne par son nom, adopté ou non. Lancer chaque cible une fois et vérifier l'instantané.

## 2. Importer

Écran « Import depuis Dokploy » de la section Quai (`#/quai/import`, avec `quai:admin` ; lien depuis la vue d'ensemble), ou
`POST /import/compose/preview` puis `POST /import/compose`.

1. Coller [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) (ou le lire depuis un fichier), le projet relevé, le `.env`
   résolu, et garder « lire l'environnement des conteneurs » : Quai y prend les valeurs absentes du `.env` et les labels Traefik que
   Dokploy pose sur les conteneurs (les domaines ne sont pas dans le compose).
2. **Aperçu** : rien n'est écrit. Relire :
   - **services** : `new` (créé), `different` (garder l'existant ou remplacer la définition), `error` (à corriger : variable `:?` sans
     valeur, comme `MEDIAS_NETWORK`, ou nom invalide), et pour chacun le conteneur Dokploy reconnu. Un service en erreur ne peut être que
     ignoré ;
   - **routes** : une par domaine et préfixe ; `conflict` (domaine déjà routé ailleurs) n'est jamais modifiée ;
   - **réseaux et volumes** : « Existant, adopté » pour ceux de la stack ; un réseau externe absent (`postgres-net`, réseau média) est à
     créer par `plbls.fr-infra` avant de reprendre les services qui le rejoignent ;
   - **variables**, par portée proposée : chaque variable va au seul service qui la lit (d'après le compose et les
     `deploy/<projet>/.env.example`), ou à `commun` avec un héritage par lecteur (`REDIS_PASSWORD`, `LIVEKIT_API_SECRET`). Les cas à
     trancher : référence Vault non résolue ou valeur absente (à saisir ensuite dans le coffre), variable sans lecteur connu (choisir une
     portée parmi les candidats, ou l'ignorer). Les `*_TAG` et `MEDIAS_NETWORK` sont ignorés : ils ne servent qu'au compose. Une valeur
     secrète n'est jamais affichée. Seules les clés en `_KEY`, `_SECRET`, `_TOKEN`, `_PASSWORD`, `_PASS` ou en référence Vault dans un
     `.env.example` sont secrètes : passer en secret dans le coffre toute autre valeur sensible ;
   - **avertissements** par service : champs non repris (`container_name`, `expose`, labels autres que Traefik…).
3. **Stratégie** : l'import crée chaque service en `recreation`. Pour un service HTTP sans état, sans port publié et sans volume écrit,
   `bleu-vert` reprend sans coupure (`PUT /services/{name}` avec `"strategy": "bleu-vert"` après l'import). Restent en `recreation` :
   `redis`, `aegis` (port `127.0.0.1:7421`), `livekit` (ports), et ce qui écrit dans un volume (`estompe-api`, `cdn`, `entracte-api`,
   `sillon-api`, `regie-api`, `transcribe`).
4. **Appliquer** (confirmation) : dans une transaction, services créés à l'état voulu arrêté (rien ne démarre dans Docker), routes
   ajoutées, réseaux et volumes adoptés, variables ajoutées au **brouillon** du coffre. Rien n'est écrit dans le coffre à ce stade.

Réimporter la même stack donne tout « identique » : un import se refait sans risque après une correction.

## 3. Appliquer le brouillon du coffre

Section « Variables et secrets » (`#/quai/coffre`) : relire le brouillon portée par portée, compléter les valeurs à saisir (références
Vault non résolues), passer en secret ce qui doit l'être, puis « Revoir et appliquer » **sans redéploiement** (aucun conteneur de Quai ne
tourne). Une variable absente du coffre fait échouer la création du conteneur qui l'interpole (`${REDIS_PASSWORD}` dans la commande de
redis) : la reprise échoue alors proprement, le conteneur Dokploy est gardé ou redémarré.

## 4. Reprendre, service par service

Fiche de chaque service : encart « Conteneur Dokploy » (nom, état, santé, image), bouton **Reprendre** (`POST /services/{name}/takeover`,
`quai:operate`), suivi en direct comme un déploiement (étapes Image, Démarrage, Santé, Bascule, Conteneur Dokploy ; historique
« Reprise »). La vue d'ensemble marque « Dokploy » les services encore servis par leur conteneur d'origine.

- `bleu-vert` : le conteneur de Quai démarre à côté de celui de Dokploy, sa santé est attendue, la cible du proxy bascule si le service
  est routé, puis le conteneur Dokploy est arrêté (pas supprimé). Sans coupure sur le réseau Docker : l'alias `<service>` désigne les
  deux pendant la cohabitation.
- `recreation` : le conteneur Dokploy est arrêté d'abord, puis celui de Quai est créé et démarré ; coupure assumée le temps du
  démarrage. Santé en échec : le conteneur de Quai est supprimé, celui de Dokploy redémarré.

**Sauvegarder avant de reprendre un service avec état** (un volume écrit : `redis`, `estompe-api`, `cdn`, `entracte-api`, `sillon-api`,
`regie-api`, `transcribe`) : lancer sa cible de volumes juste avant la reprise. Le conteneur Dokploy n'est pas mis en pause pendant
l'archive (seuls ceux de Quai le sont) ; pour une copie à froid, l'arrêter le temps de la sauvegarde. Une restauration vers l'origine
est refusée tant qu'il tourne.

Après chaque reprise : santé du service (fiche, `GET /reconciliation` sans écart pour lui), journaux de ses clients.

**Ordre conseillé**, d'après les dépendances (`depends_on` et dépendances de Quai lui-même) :

1. **`redis`** d'abord : `auth-gateway`, `aegis` et `estompe-api` l'attendent en `healthy`. Le reprendre avant eux évite qu'un démarrage
   de leurs services Quai (redémarrage de l'hôte, `start`) démarre aussi le service `redis` de Quai, voulu arrêté, à côté de celui de
   Dokploy et sur le même volume. Recréation : quelques secondes de coupure, les clients se reconnectent par l'alias `redis`
   (persistance AOF dans le volume adopté).
2. **Services internes sans domaine** (`transcribe`) : aucune incidence sur le trafic public.
3. **Fenêtre de maintenance**, d'un trait jusqu'à la bascule de 443 (section 6), puisqu'un service public repris perd son trafic
   public jusque-là :
   - **`aegis`** en premier : Quai le joint sur `127.0.0.1:7421`, que tient l'un ou l'autre conteneur. Recréation : la requête est
     autorisée avant l'arrêt de celui de Dokploy, la reprise se poursuit sans aegis ; pendant les secondes sans aegis, l'API refuse
     (droits gardés 30 s). Si la reprise échoue et que l'API ne répond plus : `docker stop quai-aegis` puis `docker start <conteneur
     Dokploy d'aegis>` ;
   - les services publics (`estompe-api` et `livekit` ensemble, `estompe-web`, `entracte-api`, `sillon-api`, `sablier-api`,
     `tirelire-api`, `regie-api`, `cdn`), ceux de `plbls.fr-infra` dans le même temps ;
   - **`auth-gateway` en dernier** : dès que celui de Dokploy est arrêté, Traefik ne sert plus `security.plbls.fr` et l'authentification
     de Quai échoue jusqu'à ce que `quai-proxy` ait le certificat de ce domaine. Lancer la reprise, la suivre jusqu'au bout, puis enchaîner
     la bascule. Un jeton Bearer obtenu avant ne sert pas : il est vérifié par le gateway à chaque requête (cache de 30 s).

## 5. Vérifier

- vue d'ensemble : plus aucun badge « Dokploy », aucun écart ; `GET /reconciliation` : `legacy_running` absent ;
- chaque service : santé, conteneur `quai-<service>` « à jour » (onglet Configuration de la fiche), variables de sa portée et héritages
  dans le coffre ;
- `GET /routes` : chaque route a une cible (`target` non nul) ;
- volumes et réseaux : « adopté » dans les fiches, `GET /volumes`, `GET /networks`.

## 6. Bascule de 443

Prérequis : chaque service routé tourne dans Quai, ceux de `plbls.fr-infra` compris, donc chaque route a une cible. Puis, d'un trait :

1. arrêter Traefik : `docker ps` pour son nom (`dokploy-traefik` sur une installation courante ; service Swarm selon la version :
   `docker service scale <service>=0`) ; `docker update --restart=no` sur un conteneur, pour qu'il ne revienne pas ;
2. `sudo systemctl enable --now quai-proxy.socket quai-proxy.service` ;
3. `journalctl -u quai-proxy -f` : routes chargées, puis un certificat par domaine (ACME HTTP-01 sur le port 80, DNS-01 pour un domaine `proxied` chez Cloudflare). Tant que le certificat
   d'un domaine manque, HTTPS y échoue ; `security.plbls.fr` et `auth.plbls.fr` (Keycloak) compris, et avec eux toute authentification,
   celle de Quai comprise ;
4. vérifier chaque domaine (`curl -sI https://<domaine>/`, connexion à Estompe), puis l'API de Quai par le tunnel (`GET /me`).

## Retour arrière

Tant que les conteneurs d'origine existent (avant `release-origin`) :

- **un service** : **Rendre à Dokploy** dans sa fiche (`POST /services/{name}/handback`, `quai:operate`) : les conteneurs de Quai sont
  arrêtés et supprimés, celui de Dokploy redémarré, la cible du proxy remise sur lui ; le service reste déclaré, voulu arrêté. Ordre
  inverse de la reprise (`auth-gateway` d'abord, `redis` en dernier) ;
- **API injoignable** (aegis ou gateway tombés) : `docker stop quai-<service>` puis `docker start <conteneur Dokploy>`, aegis et
  `auth-gateway` d'abord ; Quai n'y voit que des écarts, à régler ensuite par `handback` ;
- **après la bascule de 443** : `sudo systemctl disable --now quai-proxy.service quai-proxy.socket`, relancer Traefik (`docker start`,
  ou `scale` à 1, et remettre sa politique de redémarrage), puis rendre les services à Dokploy.

Ne pas redéployer la stack dans Dokploy pour revenir en arrière : il recréerait des conteneurs à côté de ceux de Quai encore en place.
Quai peut rester installé sans proxy, tous les services rendus : il ne touche plus aucun conteneur d'origine.

## 7. Fin

1. Quelques jours après la bascule, pour chaque service : **Supprimer le conteneur Dokploy** dans sa fiche
   (`POST /services/{name}/release-origin`, `quai:admin`) : plus de retour arrière possible, les volumes restent (adoptés). Un volume
   adopté reste protégé contre la suppression jusqu'à `POST /volumes/{name}/release`.
2. Supprimer la copie du `.env` résolu.
3. **Portainer** : une interface, rien à reprendre ; arrêter et supprimer son conteneur.
4. **Dokploy** : arrêter ses propres conteneurs (Dokploy, sa base, son redis ; Traefik l'est déjà) sans supprimer l'application de la
   stack depuis son interface, qui pourrait retirer ses volumes et réseaux, adoptés et utilisés par Quai (`<projet>_default`,
   `<projet>_redis`, `<projet>_redis-data`…). `dokploy-network` reste tant qu'`auth-gateway` y joint Keycloak.
5. Les changements de secrets passent désormais par le brouillon du coffre (application avec redéploiement), les mises à jour d'images
   par un déploiement de Quai ; Vault n'est plus lu au déploiement.
6. Mettre à jour [`deploy/README.md`](../../deploy/README.md) (et le compose, qui ne sert plus qu'à l'import) et `plbls.fr-infra`
   (#502) une fois la migration finie.
