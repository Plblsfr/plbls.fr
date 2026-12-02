# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit), le coffre des variables et secrets, le proxy public (`quai-proxy`), le déploiement
(bleu-vert ou recréation, historique, rollback), les sauvegardes chiffrées vers un stockage S3, et la section Quai de l'app.

| Où | Quoi |
|---|---|
| `api/quai` | API Rust (axum), binaires `quai` et `quai-proxy`, membre du workspace Cargo ; base SQLite locale |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/quai/quai.service`](../../deploy/quai/quai.service), [`quai.socket`](../../deploy/quai/quai.socket) | unités systemd de l'hôte |
| [`deploy/quai/quai-proxy.service`](../../deploy/quai/quai-proxy.service), [`quai-proxy.socket`](../../deploy/quai/quai-proxy.socket) | unités du proxy public (80 et 443) |
| `web/estompe/src/sections/quai/` | section Quai de l'app (web, PWA, Windows, Android) |
| [`deploy/quai/.env.example`](../../deploy/quai/.env.example) | secrets ; valeurs non secrètes dans [`plbls.env`](../../plbls.env) (section Quai) |
| [`installation.md`](installation.md) | installation sur le VPS depuis une release signée, mise à jour, retour arrière, publication d'une version |
| [`migration.md`](migration.md) | passage de Dokploy, Portainer et Traefik à Quai |

## Permissions

Déclarées à aegis par manifeste (application `quai`, jeton `AEGIS_TOKEN_QUAI`, renvoyé toutes les 10 minutes), fermées par défaut et
indépendantes : aucune n'entraîne l'autre, un compte d'administration reçoit les trois.

| Permission | Ouvre |
|---|---|
| `quai:read` | services, conteneurs, images, volumes, réseaux, routes du proxy, écarts de réconciliation, journal d'audit, métadonnées du coffre et valeurs non secrètes, historique et suivi en direct des déploiements, destination (sans secret), cibles, exécutions, instantanés et restaurations des sauvegardes (puis métriques et journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service ; déployer une version, l'annuler avant la bascule, revenir à une version précédente ; lancer une sauvegarde, vérifier un instantané, resynchroniser l'index des instantanés |
| `quai:admin` | déclarer, modifier, supprimer un service ou une route du proxy ; créer un volume ou un réseau, supprimer un volume ; brouillon, import et écriture du coffre, lecture d'une valeur secrète ; destination et cibles des sauvegardes, lecture de la clé de backup, restauration (puis mise à jour de Quai) |

Chaque route relève d'une permission ou d'une exception motivée (`GET /healthz`, `GET /me`) : la table des routes l'impose
(`api/quai/src/routes.rs`) et un test parcourt toutes les routes (401 sans session ou avec une session invalide, 403 sans la permission,
y compris pour un compte qui a les deux autres). `GET /me` rend `permissions: {read, operate, admin}`. aegis injoignable : 503
`aegis_unavailable` sur les routes soumises à une permission ; `GET /me` répond quand même, droits faux. Sans `AEGIS_TOKEN_QUAI`, tout est refusé.

Authentification : cookie de session du gateway (`__Secure-plbls_sid`) ou `Authorization: Bearer`, vérifié par `GET /auth/me` du gateway
(cache de 30 s, droits aussi gardés 30 s au plus). Requête modifiante avec cookie : `Origin` dans `QUAI_ALLOWED_ORIGINS`, sinon 403
`bad_origin` ; CORS avec identifiants pour ces seules origines.

## Services

Un service est une ligne de la table `services` : image et tag, commande, variables non secrètes (`env`), volumes (nommés, ou chemin
absolu de l'hôte, jamais `/` ni le socket Docker), réseaux, ports publiés (sur `127.0.0.1` par défaut ; aucun en `bleu-vert`, où deux
conteneurs tournent pendant la bascule), healthcheck, stratégie de déploiement (`bleu-vert` ou `recreation`, `recreation` par défaut),
politique de redémarrage de Docker (`unless-stopped` par défaut), délai d'arrêt (SIGTERM puis SIGKILL, 10 s par défaut), délai de
drainage (`drain_timeout_s`, 30 s par défaut, 1 h au plus) et état voulu (`running` ou `stopped`, posé par les actions et par un
déploiement réussi). Un champ inconnu est refusé.

Healthcheck : `["CMD", …]` ou `["CMD-SHELL", "…"]` est le healthcheck de Docker (Quai lit l'état de santé du conteneur) ;
`["HTTP", "<port>", "<chemin>"]` (2xx ou 3xx attendu) et `["TCP", "<port>"]` sont sondés par Quai depuis l'hôte, à l'IP du conteneur,
sans outil dans l'image. Réglages communs : `interval_s` (10), `timeout_s` (5), `retries` (3 échecs de suite), `start_period_s` (0 ;
les échecs n'y comptent pas).

- **Démarrer** : sans conteneur, Quai tire l'image absente, crée les réseaux et volumes nommés absents (étiquetés Quai), crée
  `quai-<service>` (alias `<service>` sur chaque réseau) puis le démarre ; sinon il démarre les conteneurs arrêtés du service.
- **Arrêter** : arrêt propre de chaque conteneur du service, avec son délai. **Redémarrer** : redémarrage, ou démarrage si rien ne tourne.
- **Modifier** remplace la définition sans toucher aux conteneurs : ils deviennent « pas à jour » (écart `outdated`) jusqu'au prochain déploiement.
- **Supprimer** est refusé tant qu'un conteneur du service tourne ; les conteneurs arrêtés sont retirés, les volumes gardés.

Une action à la fois par service (verrou par nom). Chaque conteneur créé porte `fr.plbls.quai.gere=true`, `fr.plbls.quai.service=<nom>` et
`fr.plbls.quai.empreinte=<empreinte>`, qui détecte un conteneur créé d'une autre version de la définition (la stratégie et le délai de
drainage n'y entrent pas) ou avec d'autres valeurs du coffre : l'empreinte inclut un HMAC-SHA256 des variables et secrets injectés (clé,
mode d'injection, valeur), sous une clé dérivée de la clé maîtresse (HKDF) ; elle ne révèle rien des valeurs. Changer une valeur du coffre
rend donc les conteneurs des services concernés « pas à jour ». Seuls ces conteneurs, et les volumes étiquetés Quai, sont modifiés ; les autres sont listés et comptés, jamais touchés.

## Coffre

Variables et secrets des services, dans un seul modèle : une entrée (table `coffre`) est une portée (`commun` ou un nom de service ;
aucun service ne peut s'appeler `commun`), une clé, une valeur, un drapeau `secret`, une injection (`env` ou `file`), une description,
et ses dates de création, de modification et de rotation (`rotated_at`, posée quand la valeur d'un secret change). Une variable non
secrète est stockée en clair ; un secret est chiffré (XChaCha20-Poly1305, clé dérivée de la clé maîtresse par HKDF-SHA256 pour chaque
entrée, portée et clé en données associées : un chiffré copié sur une autre entrée ne se déchiffre pas). Les clairs sont effacés de la
mémoire après usage (`zeroize`).

**Injection.** Un service reçoit ses propres entrées et les clés communes qu'il déclare hériter (table `heritages`) ; sa propre entrée
l'emporte sur la commune, et le coffre sur les `env` de la définition. Rien d'autre : plus d'`env_file` partagé. `env` : variable
d'environnement du conteneur ; `file` : fichier `/run/secrets/<CLE>` en lecture seule, monté depuis `QUAI_SECRETS_DIR/<service>/<CLE>`
(tmpfs de `/run`, dossier 0700, fichier 0444), réécrit à chaque création de conteneur et au démarrage de Quai. L'injection se fait à la
création du conteneur (démarrage d'un service sans conteneur) : un conteneur existant garde ses anciennes valeurs jusqu'à sa recréation.

**Jamais de valeur secrète en sortie.** Aucune réponse JSON ne contient une valeur secrète, ni le journal d'audit, ni les logs (un test
parcourt toutes les routes et capture les logs) ; une clé qui a été secrète, même basculée en clair dans un brouillon, n'y montre pas sa
valeur avant application. Seule `POST /vault/scopes/{scope}/{key}/reveal` la rend, avec `quai:admin` et `{"confirm": true}`, et chaque
lecture, acceptée ou refusée, est inscrite au journal (`vault.reveal`). Écrire ou remplacer un secret n'exige pas de le lire.

**Brouillon.** On n'écrit pas directement dans le coffre : chaque compte (`sub`) a un brouillon, liste d'opérations sur plusieurs portées
(`set`, `delete`, `rename`, `set_secret`, `inherit`, `uninherit`), chiffrées en base comme le coffre. `GET /vault/draft` rend les
opérations (sans valeur), les changements par portée, les services dont les variables injectées changeraient et les opérations devenues
inapplicables (une clé supprimée entre-temps par un autre compte). `DELETE` l'abandonne. `POST /vault/draft/apply` écrit tout dans une
transaction ou rien (409 `draft_conflict` si une opération ne s'applique plus) ; avec `redeploy: true`, chaque service concerné est
ensuite redéployé (trait `Redeployeur`, implémentation `ParStrategie`) : un service `bleu-vert` voulu démarré passe par un déploiement
bleu-vert de la version en place (même digest, section Déploiement), sans coupure ; les autres sont recréés (`ParRecreation` : arrêt,
suppression, création avec les nouvelles valeurs ; un service voulu arrêté perd seulement ses conteneurs arrêtés, recréés à son
prochain démarrage). Renommer ou supprimer une clé commune
met à jour les héritages.

**Import `.env`.** `POST /vault/import/preview` compare un texte collé (format `.env` ou onglet Environment de Dokploy : `export` admis,
guillemets simples ou doubles, multilignes, commentaires et lignes vides ignorés, dernière valeur gardée pour une clé répétée) au coffre
après le brouillon de l'appelant : `new`, `changed`, `same`, ou `to_decide` pour une référence `${{vault.…}}` (ignorée par défaut : saisir
la valeur) et pour une valeur identique à la clé commune (héritée par défaut plutôt que copiée). Une nouvelle clé en `_KEY`, `_SECRET`,
`_TOKEN`, `_PASSWORD` ou `_PASS` est secrète (`detect_secrets: false` pour l'éviter). `POST /vault/import` ajoute ces changements au
brouillon, avec les `decisions` (`skip`, `import`, `inherit`) par clé. Une clé absente du collage n'est jamais supprimée.

**Lecture.** `GET /vault` (portées et comptes, changements du brouillon de l'appelant), `GET /vault/scopes/{scope}` (entrées, services
qui les utilisent, clés héritées), `GET /vault/search?q=` (clés, valeurs non secrètes, noms de service), avec `quai:read`.

**Clé maîtresse.** 32 octets bruts, lue au démarrage dans `$CREDENTIALS_DIRECTORY/master.key` (credential systemd), sinon dans
`QUAI_MASTER_KEY_FILE` ; Quai refuse de démarrer si le fichier manque, n'a pas 32 octets ou est accessible à d'autres que son
propriétaire. L'unité la passe par `LoadCredential=master.key:/etc/quai/master.key` : le fichier reste à root (0400), systemd le
confie au service. Avec un TPM, `systemd-creds encrypt --name=master.key /etc/quai/master.key /etc/quai/master.key.cred` puis
`LoadCredentialEncrypted=master.key:/etc/quai/master.key.cred` à la place (et le clair supprimé, après la copie de secours).

Copie de secours hors du VPS, à faire à l'installation : sans la clé, les secrets du coffre sont perdus (la base seule ne suffit pas),
et la sauvegarde de `quai.db` et la clé ne sont jamais au même endroit ; procédure dans [installation](installation.md#copie-de-secours-de-la-clé-maîtresse).

## Proxy

`quai-proxy` remplace Traefik : binaire frère de `quai` (même crate), avec sa propre unité et ses sockets 80 et 443, pour qu'un
redémarrage ou une mise à jour de l'API ne coupe pas le trafic ; il lit les routes dans la base SQLite et Quai le pilote par une socket
Unix locale. Il est bâti sur Pingora (Cloudflare, variante rustls, sans OpenSSL) : `quai-proxy` accepte lui-même les connexions (sockets systemd)
et confie chaque flux au proxy HTTP de Pingora.

**Routes.** Une route (table `routes`, `GET/POST /routes`, `GET/PUT/DELETE /routes/{id}`) relie un domaine et un préfixe de chemin
facultatif (`/api` couvre `/api` et `/api/…`, pas `/apix` ; le plus long préfixe l'emporte, le chemin est transmis tel quel) à un
service et un port interne, avec ses options : taille maximale du corps (10 Mio par défaut, 413 au-delà, annoncée ou reçue), délai
de connexion (5 s) et de lecture (60 s, sans effet sur un websocket ouvert), websockets permis (oui). Plusieurs domaines par service ;
un couple domaine et préfixe n'a qu'une route (409 `route_conflict`) ; la route disparaît avec son service. Pas de joker : le DNS-01
qu'il exige est hors périmètre (le trait `DefiDns` attend son implémentation Cloudflare).

**Cibles.** Les conteneurs sont joints depuis l'hôte par leur IP sur leur réseau Docker (inspect ; premier réseau de la définition),
jamais par leur nom. La table `cibles` garde l'IP qui reçoit le trafic de chaque service. Quai la met à jour après un démarrage, un
redémarrage, une recréation et à chaque réconciliation, quand un seul conteneur du service tourne et que son IP a changé (pendant un
bleu-vert, deux tournent : la cible ne bouge que par `basculer`). Route sans cible : 503 ; domaine ou chemin inconnu : 404.

**Requêtes.** HTTP (80) redirige en 308 vers HTTPS, sauf `/.well-known/acme-challenge/` (réponses aux défis ACME). HTTPS (443) :
TLS 1.2 et 1.3 par rustls, certificat choisi par SNI (nom exact, puis joker `*.parent`), HTTP/2 et HTTP/1.1 (ALPN), websockets.
`X-Forwarded-For` (IP du client), `X-Forwarded-Proto` (`https`) et `X-Forwarded-Host` sont réécrits ; ceux du client, avec
`X-Forwarded-Port`, `X-Real-IP` et `Forwarded`, sont retirés. Le `Host` d'origine est transmis.

**Bascule et drainage.** La table de routage est un `ArcSwap` : une bascule la remplace d'un coup, aucune requête ne voit d'état
intermédiaire. Chaque requête transmise (websocket compris, pour toute sa durée) tient un jeton sur l'IP de sa cible, compté par cible.
Pour la brique de déploiement, dans l'API (`api/quai/src/proxy/cibles.rs`) :

- `basculer(&state, service, nouvelle_ip)` écrit la cible en base puis demande à `quai-proxy` de recharger sa table ; au retour, plus
  aucune nouvelle requête ne part vers l'ancienne IP. Erreurs : `not_found` (service inconnu), `proxy_unavailable` (proxy injoignable :
  la base est à jour, il la relira dans les 5 s).
- `drainer(&state, ancienne_ip, délai)` attend que les connexions ouvertes vers l'ancienne IP se ferment, ou le délai (1 h au plus), et
  rend `Drainage { restantes, attendu_ms }` : `restantes > 0` veut dire que le délai a coupé court, le déploiement envoie alors SIGTERM.
  Refus `proxy_refused` si l'IP reçoit encore le trafic d'un service (basculer d'abord).

Limite connue de Pingora 0.9.1 : quand l'amont répond 101 avant que le proxy ait transmis la fin (vide) de la requête d'upgrade, la fin
est prise pour celle du tunnel et le websocket est coupé juste après l'upgrade ; rare, sous charge, le client se reconnecte.

Dans le proxy, les mêmes opérations sont `Aiguilleur::basculer` et `Aiguilleur::drainer` ; l'API passe par le trait `Aiguillage`
(`ClientProxy` en production). Socket de contrôle (`QUAI_PROXY_CONTROL_SOCKET`, 0660, groupe `quai`) : une commande JSON par ligne,
`{"command":"reload"}`, `{"command":"drain","target":"<ip>","timeout_ms":…}`, `{"command":"status"}` (routes, cibles, connexions
ouvertes par IP), réponse `{"ok": true, …}` ou `{"ok": false, "error": "…"}`. Le proxy relit aussi la base toutes les 5 s.

**Certificats.** ACME HTTP-01 (`instant-acme`), annuaire `QUAI_ACME_DIRECTORY` (Let's Encrypt ; staging pour essayer, `off` en dev) :
un certificat par domaine des routes, demandé dès qu'un domaine apparaît, renouvelé à 30 jours de l'expiration (vérification toutes les
6 h, une heure de pause après un échec). Certificats (chaîne et clé) et compte ACME sont chiffrés en base (tables `certificats`,
`acme_comptes`) avec le chiffrement du coffre, sous une clé propre au proxy (`/etc/quai/proxy.key`) : le processus exposé à Internet
ne détient pas la clé maîtresse et ne peut pas lire les secrets des services.

## Déploiement

Déclenchement manuel : `POST /services/{name}/deployments {"tag": "…"}` (`quai:operate`) déploie `image:tag` (image de la
définition) en tâche de fond et répond 202 avec le déploiement. Quai tire l'image puis l'épingle par son digest (`sha256:…`, digest du
registre, à défaut l'identifiant de l'image locale) : le conteneur est créé depuis `image@digest`, et un tag déplacé ensuite ne change
pas la version en place. La définition (tag) et l'état voulu (`running`) ne sont écrits qu'après un déploiement réussi.

**bleu-vert** (HTTP sans état). Nouveau conteneur à côté de l'ancien, nom distinct `quai-<service>-<couleur>` (`vert`, puis `bleu`,
en alternance), étiqueté comme les autres plus `fr.plbls.quai.couleur` et `fr.plbls.quai.deploiement=<id>`, avec les valeurs du coffre
injectées ; attente du healthcheck (ci-dessus ; sans healthcheck, le conteneur doit tourner) ; `basculer` du proxy vers sa nouvelle IP
(section Proxy) ; `drainer` l'ancienne IP pendant le délai de drainage du service ; arrêt de chaque ancien conteneur (SIGTERM, SIGKILL
après le délai d'arrêt) puis suppression. Nouvelle version malsaine (healthcheck en échec, conteneur arrêté, délai dépassé) : elle est
arrêtée et supprimée, l'ancienne n'a jamais été touchée, le déploiement est en échec. quai-proxy injoignable à la bascule : la base est à
jour, Quai attend son prochain rechargement (5 s), puis le délai de drainage entier faute de compter les connexions.
Service sans route du proxy : rien à basculer, le bleu-vert se réduit à démarrer la nouvelle version, attendre sa santé, puis arrêter et
supprimer l'ancienne (les deux tournent un moment, l'alias réseau `<service>` les désigne toutes deux).

**recreation** (redis, livekit, postgres). Arrêt propre de l'ancien conteneur (gardé), création et démarrage du nouveau, santé ; la
coupure est assumée. Échec : le nouveau est supprimé et l'ancien redémarré ; succès : l'ancien est supprimé et la cible du proxy suit.

**Un à la fois, annulation.** Un déploiement tient le verrou du service (celui des actions) jusqu'à sa fin : un second est refusé (409
`deployment_in_progress`), une action attend. `POST …/deployments/{id}/cancel` annule tant que la bascule n'est pas faite (bleu-vert :
avant `basculer` ; recréation : avant l'arrêt de l'ancien) : le nouveau conteneur est supprimé, le déploiement finit `cancelled` ; après,
409 `cutover_done` (revenir en arrière par un rollback).

**Historique** (tables `deploiements` et `deploiement_evenements`). Chaque déploiement garde service, image, tag, digest, stratégie,
auteur, début et fin, résultat (`running`, `succeeded`, `failed`, `cancelled`), message, bascule faite ou non, et ses évènements : étapes
(`pull`, `create`, `health`, `switch`, `drain`, `stop_old`, `cleanup`, `restore`), essais de santé, logs du nouveau conteneur (1000 lignes
au plus), résultat. `GET /services/{name}/deployments` (par pages), `GET …/deployments/{id}` (avec les évènements), et
`GET …/deployments/{id}/events` en SSE (`quai:read`) : l'historique puis le direct, terminé par `event: end`. Un déploiement en cours
quand Quai s'arrête est marqué en échec au redémarrage.

**Rollback.** `POST …/deployments/{id}/rollback` (`quai:operate`) relance un déploiement de la version d'un déploiement réussi (image,
tag et digest épinglé, sans retirer le tag), avec la stratégie actuelle du service ; `rollback_of` le relie à l'original.

**Migrations SQL compatibles N-1.** Les migrations de schéma sont de la responsabilité du service, au démarrage de la nouvelle version.
En bleu-vert l'ancienne version tourne encore sur la base migrée jusqu'à la fin du drainage, et un rollback relance une version
antérieure sans défaire la migration : une migration doit rester lisible et écrivable par la version N-1 (ajouter une colonne nullable ou
avec défaut, une table ; supprimer ou renommer en deux déploiements). Une migration qui casse N-1 impose la stratégie `recreation`.

## Sauvegardes

Quai sauvegarde lui-même, sans outil externe, vers un stockage objet compatible S3 (OVH Object Storage) : bases PostgreSQL, volumes
Docker et sa propre base. Format maison, chiffré de bout en bout : le stockage ne voit que des blocs chiffrés et des noms opaques.

**Destination** (table `sauvegarde_destination`, une ligne) : `endpoint` (`https://hôte[:port]`, adressage par chemin
`https://<endpoint>/<bucket>/<clé>`), `region`, `bucket`, `prefix`, `access_key_id` et `secret_access_key`. Client S3 interne
(signature AWS SigV4 sur `reqwest` : PUT, GET, DELETE, ListObjectsV2 paginé ; trois essais sur une erreur passagère). Le secret S3 est
scellé en base sous la clé maîtresse (chiffrement du coffre, domaine propre) et n'est jamais rendu. `PUT /backups/destination` teste
l'accès avant d'enregistrer : il initialise le dépôt sous le préfixe s'il est vide, sinon vérifie que la clé de backup lui correspond, puis
resynchronise l'index local. Erreurs : `backup_key_mismatch` (409, clé différente de celle du dépôt), `storage_denied` (identifiants
refusés), `storage_unavailable` (502, stockage injoignable), `invalid` (champ refusé, bucket introuvable). `secret_access_key` absent
garde le secret en place.

**Dépôt.** Sous `<prefix>/` :

- `config` : JSON en clair `{version: 1, id, controle}`, `controle` étant un texte connu scellé sous la clé de backup (une autre clé est
  refusée : `backup_key_mismatch`) ;
- `blocs/<2 premiers hex>/<id>` : découpage à taille variable (FastCDC : moyenne 1 Mio, de 256 Kio à 4 Mio), `id` = HMAC-SHA256 du
  clair sous une clé dérivée de la clé de backup ; contenu compressé (zstd) puis chiffré (XChaCha20-Poly1305, `id` en données
  associées). Un bloc déjà présent n'est pas renvoyé (déduplication entre éléments, exécutions et cibles) ;
- `instantanes/<cible>/<id>` : manifeste scellé (cible, date, éléments `{nom, genre, taille, blocs}`, taille totale, taille
  nouvellement envoyée). `id` = `<AAAAMMJJTHHMMSSZ>-<8 hex>`.

Les clés de chiffrement des blocs, des manifestes, du contrôle et des `id` sont dérivées de la clé de backup (HKDF-SHA256, un domaine
par usage). Le dépôt ne dépend pas de Quai : la clé de backup suffit à le relire.

**Clé de backup.** 32 octets aléatoires créés à la première configuration de la destination, distincts de la clé maîtresse (qui n'est
jamais envoyée), scellés en base sous la clé maîtresse. `key_fingerprint` (16 hex) permet de reconnaître une copie. Copie de secours :
`POST /backups/key/reveal {"confirm": true}` (`quai:admin`, journalisé `backup.key.reveal`, acceptée ou refusée) rend la clé en base64 ;
seule route qui la rend. Reprise sur un nouveau VPS : `PUT /backups/destination` avec `backup_key` (base64), qui doit correspondre au
dépôt ; procédure dans [installation](installation.md#reprise-sur-un-nouveau-vps). Sans la clé de backup, les sauvegardes sont
illisibles : sa copie est gardée à part de la clé maîtresse et de la sauvegarde de `quai.db`.

**Cibles** (table `sauvegarde_cibles`, `GET/POST /backups/targets`, `PUT/DELETE /backups/targets/{id}`). Un nom (celui des instantanés
dans le dépôt, fixe), un genre (fixe), une planification, une rétention et `enabled`. Supprimer une cible garde ses instantanés et son
historique.

- `postgres` : liste des bases (`psql -At -c "select datname from pg_database where not datistemplate and datallowconn"`, ou
  `databases` explicite), puis `pg_dump -Fc` de chaque base, un élément par base. Conteneur éphémère (`postgres:17-alpine`, réseau
  `postgres-net`, hôte `postgres-main`, port 5432, utilisateur `postgres`, tous réglables). Mot de passe : référence `{scope, key}`
  vers une entrée du coffre (`password`), lue côté serveur au lancement, passée en `PGPASSWORD`, jamais rendue ni journalisée.
- `volumes` : une archive tar par volume Docker (conteneur éphémère `alpine:3.21`, volume monté en lecture seule). `pause: true` met en
  pause (`docker pause`) les conteneurs gérés par Quai qui montent le volume pendant l'archive ; ils sont repris ensuite, même en cas
  d'échec (une reprise impossible fait échouer l'élément et s'écrit en erreur dans les logs).
- `etat` : base SQLite de Quai, copiée par `VACUUM INTO` (cohérente sans arrêt). Elle contient le coffre et le secret S3, chiffrés sous
  la clé maîtresse : la restaurer sans la clé maîtresse ne sert à rien.

Conteneurs éphémères : étiquetés `fr.plbls.quai.ephemere=sauvegarde`, ignorés par la réconciliation (ni géré ni `orphan`), image tirée si
absente, supprimés après usage (six heures au plus pour une copie, dix minutes pour une liste). Les fichiers intermédiaires passent par
`QUAI_BACKUP_DIR` (sous-dossier `executions/<id>`, 0700, monté en `/transit` dans les conteneurs éphémères) et sont effacés dès
l'envoi ; le dossier est vidé au démarrage de Quai.

**Exécutions** (tables `sauvegarde_executions` et `sauvegarde_execution_elements`). Une seule opération de sauvegarde à la fois pour tout
Quai (exécution, vérification, restauration, resynchronisation ou configuration de la destination) : un lancement manuel
(`POST /backups/targets/{id}/run`, `quai:operate`, 202) est refusé pendant une autre (409 `backup_in_progress`), un lancement planifié
attend son tour. Chaque élément est copié puis envoyé à son tour ; un élément en échec (volume illisible, base injoignable) fait
échouer l'exécution, mais les autres sont tout de même envoyés et un instantané est écrit dès qu'un élément a réussi. Après l'envoi,
vérification légère (manifeste relu, tous ses blocs présents). Après une exécution entièrement réussie : rétention de la cible, puis
ramasse-miettes des blocs qu'aucun instantané ne référence, puis mesure de l'occupation du dépôt (`storage_size`). Une exécution en cours
quand Quai s'arrête est marquée en échec au redémarrage (les restaurations aussi). Historique : `GET /backups/runs` (`target`, `limit`,
`before`) et `GET /backups/runs/{id}` (détail par élément : taille, octets envoyés, blocs nouveaux et réutilisés, durée, erreur).

**Planification.** `schedule` : cron à 5 champs (minute heure jour mois jour-de-semaine, `0` ou `7` = dimanche, noms `SUN`…`SAT`
admis), à l'heure locale de l'hôte ; absent, lancement manuel seulement. Quai regarde toutes les 30 s les échéances passées depuis le
tour précédent : plusieurs échéances manquées (Quai arrêté, exécution longue) donnent une seule exécution. Quand le jour du mois et le
jour de la semaine sont tous deux restreints, les deux doivent correspondre (et non l'un ou l'autre comme dans cron).

**Rétention** `{hourly, daily, weekly, monthly}` (0 = aucun, 1000 au plus) : on garde le plus récent instantané de chaque heure, jour,
semaine ISO et mois, dans la limite de chaque nombre, à l'heure locale ; le plus récent est toujours gardé. Les autres instantanés de la
cible sont supprimés du dépôt et de l'index.

**Intégrité.** Vérification complète (chaque bloc téléchargé, déchiffré, son `id` recalculé) : à la demande
(`POST /backups/snapshots/{id}/verify`, `quai:operate`, 202) et planifiée par `QUAI_BACKUP_VERIFY_SCHEDULE` (dimanche 05:00 par défaut)
sur le dernier instantané de chaque cible. État par instantané : `unverified`, `verified`, `failed` (avec message : blocs manquants ou
altérés).

**Index local** (table `sauvegarde_instantanes`) : copie des métadonnées des instantanés (cible, `id`, date, tailles, éléments, état de
vérification). La vérité est le dépôt : `POST /backups/snapshots/refresh` (`quai:operate`) le relit, en gardant l'état de vérification
des instantanés connus ; la configuration de la destination fait de même. `GET /backups/snapshots` (`target`), `GET /backups/snapshots/{id}`.

**Alertes.** Chaque échec d'exécution, de vérification ou de restauration passe par le trait `Alerteur` (`src/alertes.rs`) ;
l'implémentation actuelle l'écrit en erreur dans les logs (`alerte : …`). Ni e-mail ni notification pour l'instant.

**Restauration** (`POST /backups/snapshots/{id}/restore`, `quai:admin`, 202, table `sauvegarde_restaurations`, `GET /backups/restores`).
Double confirmation : `{"element": "<nom>", "mode": "original" | "copy", "copy_name"?, "confirm": true, "confirm_name": "<nom>"}`,
sinon 400 `confirmation_required`. L'élément est d'abord reconstitué dans `QUAI_BACKUP_DIR/restaurations/<id>/` (blocs vérifiés).

- `postgres` : vers la base d'origine (`createdb` si elle manque, puis `pg_restore --clean --if-exists`), ou vers une copie (`createdb`
  d'une base neuve `<base>_restauree_<AAAAMMJJHHMM>` ou `copy_name`, puis `pg_restore`). Connexion et mot de passe : ceux de la cible
  postgres du même nom (supprimée : restauration impossible).
- `volume` : vers l'origine (refusé si un conteneur hors des services Quai le monte et tourne ; les services Quai qui le montent sont
  arrêtés sous leur verrou, le volume est vidé puis l'archive extraite, et ils sont redémarrés même en cas d'échec ; volume absent :
  créé) ou vers un volume neuf `<volume>-restaure-<AAAAMMJJHHMM>` (ou `copy_name` ; refusé s'il existe).
- `etat` : vers une copie seulement, fichier `QUAI_BACKUP_DIR/restaurations/<id>/quai.db` (gardé) ; la bascule se fait à la main.

**Bascule vers un état restauré.** Quai lit sa base au démarrage seulement : le remplacer pendant qu'il tourne corromprait la base.

1. Restaurer l'élément `quai.db` en copie ; noter le chemin (`destination` de la restauration).
2. `sudo systemctl stop quai.service` (laisser `quai.socket` : les requêtes attendent) ; arrêter aussi `quai-proxy.service` s'il tourne
   (il lit la même base).
3. `sudo cp -a /var/lib/quai/quai.db /var/lib/quai/quai.db.avant-restauration`, et supprimer `quai.db-wal` et `quai.db-shm` s'ils
   existent (après l'arrêt propre, ils sont vides).
4. `sudo install -o quai -g quai -m 0660 <chemin restauré> /var/lib/quai/quai.db`.
5. `sudo systemctl start quai.service` (puis `quai-proxy.service`) ; vérifier `journalctl -u quai` (migrations appliquées, coffre
   chargé : la clé maîtresse doit être celle de la base restaurée).

Les opérations faites depuis la date de l'instantané (services, coffre, routes, historique) sont perdues ; la destination et la clé de
backup reviennent à celles de l'instantané.

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base ; les conteneurs éphémères des sauvegardes, `fr.plbls.quai.ephemere`, ne comptent pas). Les écarts sont rendus par la route et écrits dans les logs quand ils changent ; rien n'est corrigé automatiquement,
sauf au démarrage de Quai : après un redémarrage de l'hôte, `/run` est vidé et les fichiers de secrets montés ont disparu, si bien que
Docker ne peut pas relancer les conteneurs qui les montent. Quai réécrit alors les fichiers de secrets, puis démarre, pour chaque service
voulu démarré dont aucun conteneur ne tourne, son conteneur le plus récent. Seul ce cas est corrigé (un conteneur arrêté pendant que Quai
tourne reste un écart `stopped`).

## Journal d'audit

Toute requête modifiante qui passe le contrôle des droits est inscrite dans la table `journal`, acceptée ou refusée : quand, qui (`sub`
et nom), action (`service.create`, `service.update`, `service.delete`, `service.start`, `service.stop`, `service.restart`,
`service.recreate`, `volume.create`, `volume.delete`, `network.create`, `vault.draft.add`, `vault.draft.discard`, `vault.import`,
`vault.apply`, `vault.reveal`, `route.create`, `route.update`, `route.delete`, `deployment.create`, `deployment.rollback`,
`deployment.cancel`, `backup.destination.update`, `backup.key.reveal`, `backup.target.create`, `backup.target.update`,
`backup.target.delete`, `backup.run`, `backup.refresh`, `backup.verify`, `backup.restore`), cible (`service:<nom>`, `volume:<nom>`,
`network:<nom>`, `vault:draft`, `vault:<portée>`, `vault:<portée>/<clé>`, `route:<id>`, `backup:destination`, `backup:key`,
`backup:target/<id>`, `backup:snapshot/<id>`), détails (clés et portées, jamais de valeur), résultat et message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

## Section de l'app

Entrée « Quai » du rail de la messagerie, visible seulement avec `quai:read` (`GET /me` de Quai, `QUAI_PUBLIC_URL`) ; `#/quai` ramène à
l'accueil sinon. Les actions sont masquées sans leur permission (l'API refuse de toute façon) : démarrer, arrêter, redémarrer, déployer,
annuler et revenir en arrière, lancer un backup, vérifier un instantané et relire le dépôt avec `quai:operate` ; brouillon, collage `.env`,
application et lecture d'un secret, réglages des backups (destination, clé, cibles) et restauration avec `quai:admin`.
Arrêt, retour arrière, lecture d'un secret ou de la clé de backup, abandon et application du brouillon, relecture du dépôt, suppression
d'une cible et import d'une clé de backup demandent une confirmation ; une restauration, deux (choix, puis nom de l'élément retapé).
Le domaine de `QUAI_PUBLIC_URL` (`quai-api.plbls.fr`) doit mener à `127.0.0.1:7420` (`plbls.fr-infra`, pas encore fait) ; le
front appelle Quai avec le cookie du gateway (web) ou en Bearer (apps), depuis une origine de `QUAI_ALLOWED_ORIGINS`.

- **Vue d'ensemble** (`#/quai`) : résumé (services en bonne santé, écarts de la réconciliation), un bandeau par écart, tableau des services
  (domaines des routes, état d'après les conteneurs et les écarts, tag, stratégie), filtre par nom, image ou domaine, et une ligne
  des backups (`GET /backups` : dernier instantané, nombre et taille, ou dernière exécution en échec, ou destination à configurer ;
  absente si la route n'est pas lisible) qui mène à l'écran Backups. Pas encore de métriques : l'API ne les fournit pas.
- **Fiche d'un service** (`#/quai/service/<nom>`) : onglets Déploiements (déploiement en cours ou choisi, suivi en direct par SSE : étapes,
  trafic en bleu-vert, journal ; déployer un tag, historique, retour arrière), Configuration (définition et conteneurs), Domaines, Volumes,
  et un lien vers ses variables.
- **Variables et secrets** (`#/quai/coffre[/<portée>]`) : portées à gauche (point = changement en attente dans le brouillon), mode Lignes
  (chaque ligne quittée devient des opérations du brouillon ; un secret inchangé n'est ni lu ni réécrit ; l'œil lit la valeur appliquée
  par `reveal`, après confirmation), mode « Coller un .env » (aperçu, décisions pour les cas à trancher, ajout au brouillon), recherche dans
  tout le coffre, barre du brouillon (tout annuler, revoir et appliquer, avec ou sans redéploiement).
- **Backups** (`#/quai/backups`) : ligne de la destination (« Chiffrés avant l'envoi », endpoint, bucket, région, taille du dépôt),
  une carte par cible (état de la dernière exécution, contenu, échecs par élément, planification en clair (« Tous les jours à 03:00 »,
  sinon le cron), rétention, dernier instantané, prochaine échéance, lancer), activité en cours (l'écran se relit toutes les 4 s tant
  qu'une opération tourne), instantanés (intégrité, éléments, vérifier, restaurer), exécutions avec leur détail par élément (tailles,
  blocs nouveaux et réutilisés, durée, erreur), restaurations (destination ; pour l'état, le fichier rendu et la bascule à la main).
  Restauration en deux étapes : élément, puis original ou copie (nom facultatif ; l'état ne propose que la copie), puis le nom de
  l'élément retapé avant le bouton final.
- **Réglages des backups** (`#/quai/backups/reglages`, `quai:admin`) : destination (secret S3 jamais réaffiché, champ vide = inchangé ;
  import facultatif d'une clé de backup), empreinte de la clé et lecture de la clé pour la copie de secours (confirmation, affichée une
  fois, bouton copier), cibles (création, modification, suppression ; PostgreSQL : hôte, port, réseau, image, utilisateur, mot de passe
  par référence portée/clé du coffre, bases ; volumes : nom et pause ; planification, rétention, active).
- **Journal** (`#/quai/journal`) : journal d'audit, filtrable par cible.

## Exploitation

Binaire sur l'hôte (`/usr/local/bin/quai`), unité `quai.service` sous l'utilisateur système `quai`, membre du groupe `docker` : l'accès
au socket Docker vaut celui de root, d'où le durcissement de l'unité (système en lecture seule sauf `/var/lib/quai`, aucune capacité,
filtre d'appels système). `quai.socket` tient le port `127.0.0.1:7420` pendant un redémarrage : Quai reprend la socket que systemd lui
passe (`LISTEN_FDS`), sinon il écoute sur `QUAI_ADDR`.

| Variable | Défaut | Rôle |
|---|---|---|
| `QUAI_ADDR` | `127.0.0.1:7420` | adresse d'écoute sans socket systemd |
| `QUAI_DB` | `/var/lib/quai/quai.db` | base SQLite (WAL), migrations versionnées (`api/quai/migrations`) appliquées au démarrage |
| `QUAI_DOCKER_SOCKET` | `/var/run/docker.sock` | socket de Docker Engine |
| `QUAI_ALLOWED_ORIGINS` | vide | origines des fronts (CORS, CSRF) : celle d'Estompe et des apps Tauri |
| `QUAI_PUBLIC_URL` | vide | URL publique de l'API, lue par `estompe-web` au démarrage et au build des apps ; vide = pas de section Quai |
| `QUAI_GATEWAY_URL` | `GATEWAY_URL` | gateway vu de l'hôte |
| `QUAI_AEGIS_URL` | `AEGIS_URL` | aegis vu de l'hôte : `http://aegis:8080` du réseau Docker n'y est pas résolu |
| `QUAI_RECONCILIATION_SECONDES` | `60` | intervalle de la réconciliation (5 au moins) |
| `QUAI_MASTER_KEY_FILE` | `/etc/quai/master.key` | clé maîtresse du coffre quand `CREDENTIALS_DIRECTORY` n'est pas posé (credential systemd, prioritaire) |
| `QUAI_SECRETS_DIR` | `/run/quai/secrets` | fichiers des secrets injectés en fichier (tmpfs, `RuntimeDirectory=quai` gardé entre deux redémarrages de Quai) |
| `AEGIS_TOKEN_QUAI` | vide | jeton de l'application `quai` chez aegis (secret) |
| `QUAI_PROXY_CONTROL_SOCKET` | `/run/quai-proxy/controle.sock` | socket de contrôle de `quai-proxy` (lue par les deux binaires) |
| `QUAI_PROXY_KEY_FILE` | `/etc/quai/proxy.key` | clé du proxy quand `CREDENTIALS_DIRECTORY` n'est pas posé (credential `proxy.key`, prioritaire) |
| `QUAI_PROXY_HTTP_ADDR`, `QUAI_PROXY_HTTPS_ADDR` | `0.0.0.0:80`, `0.0.0.0:443` | écoute du proxy sans socket systemd |
| `QUAI_ACME_DIRECTORY` | Let's Encrypt | annuaire ACME, `off` pour n'en demander aucun |
| `QUAI_ACME_EMAIL` | vide | contact du compte ACME |
| `QUAI_BACKUP_DIR` | `/var/lib/quai/sauvegardes` | dossier de transit des sauvegardes et des restaurations (dumps, archives, copie de l'état), monté dans les conteneurs éphémères |
| `QUAI_BACKUP_VERIFY_SCHEDULE` | `0 5 * * 0` | vérification complète planifiée du dernier instantané de chaque cible (cron à 5 champs, heure locale) |

Installation, mise à jour et retour arrière depuis une release signée (`quai-vX.Y.Z`, binaires musl et unités, minisign) :
[installation](installation.md). Clé maîtresse et clé du proxy (`quai cle generer`, refuse d'écraser une clé existante) dans `/etc/quai`,
à root ; `plbls.env` en `/etc/quai/plbls.env` (lu par `PLBLS_ENV`), secrets de `secret/quai` dans `/etc/quai/quai.env` (root, 0600, lu par
systemd). `quai-proxy` tourne sous `quai-proxy`, groupe `quai` (base partagée : `UMask=0007`, `StateDirectoryMode=0770`), jamais `docker` ;
ses unités tiennent 80 et 443 par la socket, sans capacité réseau. aegis doit être joignable de l'hôte (`QUAI_AEGIS_URL`) : tant qu'il ne
l'est pas, toutes les permissions sont refusées. Passage depuis Dokploy, Portainer et Traefik : [migration](migration.md).

Dev : `just quai-dev-run` (127.0.0.1:8097, base `/tmp/quai-dev.db`, clé jetable `/tmp/quai-dev.key` créée au besoin, Docker local) ;
`just quai-proxy-dev-run` (proxy sur 127.0.0.1:8098 et 8099, même base, sans ACME). Tests : `just test-quai` (Docker simulé) ;
`cargo test -p quai -- --include-ignored` ajoute un cycle démarrer, arrêter, redémarrer sur un vrai Docker (`QUAI_TEST_DOCKER`), lancé par la CI.

## Code

| Module | Rôle |
|---|---|
| `config.rs` | variables `QUAI_*` et communes |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé (configuration, base, moteur, verrous par service, dernier rapport de réconciliation, sauvegardes), tâches périodiques |
| `base.rs` | ouverture de la base SQLite et migrations |
| `moteur/` | trait `Moteur` (conteneurs, images et digest épinglé, volumes, réseaux, journaux d'un conteneur, conteneur éphémère exécuté jusqu'à sa fin, pause et reprise) ; `docker.rs` par `bollard`, `memoire.rs` pour les tests (gestionnaire des conteneurs éphémères injectable) |
| `services/` | modèle et validation (`mod.rs`, empreinte, `SpecConteneur` d'un service), stockage (`depot.rs`), actions (`actions.rs`), routes (`http.rs`) |
| `reconciliation.rs` | comparaison base / Docker (`comparer`), tâche périodique, `GET /reconciliation` |
| `ressources.rs` | conteneurs, images, volumes, réseaux |
| `journal.rs` | journal d'audit (`noter`, `GET /audit`) |
| `coffre/` | clé maîtresse et `quai cle generer` (`cle.rs`), chiffrement (`chiffrement.rs`), modèle et injection effective (`modele.rs`), opérations du brouillon et écarts (`operations.rs`), stockage (`depot.rs`), parseur `.env` et aperçu (`import.rs`), variables et fichiers d'un conteneur (`injection.rs`), redéploiement après application (`redeploiement.rs`), routes (`http.rs`) |
| `proxy/` | routes et cibles en base (`route.rs`), table de routage (`table.rs`), bascule atomique et drainage (`aiguilleur.rs`), proxy Pingora (`passerelle.rs`), écoute et TLS (`serveur.rs`, `tls.rs`), ACME et `DefiDns` (`acme.rs`), socket de contrôle, rechargement et client `Aiguillage` (`controle.rs`), `basculer` et `drainer` côté API (`cibles.rs`), routes HTTP (`http.rs`), configuration du binaire (`config.rs`) ; binaire `src/bin/quai-proxy.rs` |
| `deploiement/` | modèle, registre des déploiements en cours (annulation, diffusion) et lancement (`mod.rs`), stockage (`depot.rs`), bleu-vert et recréation (`execution.rs`), healthchecks et sondes HTTP/TCP (`sante.rs`), `Redeployeur` du coffre selon la stratégie (`redeploiement.rs`), routes et SSE (`http.rs`) |
| `sauvegarde/` | client S3 SigV4 et stockage en mémoire (`stockage.rs`), dépôt chiffré : blocs, manifestes, vérification, ramasse-miettes (`depot.rs`), rétention (`retention.rs`), cron (`planification.rs`), destination scellée et ouverture du dépôt (`destination.rs`), cibles (`cibles.rs`), copies par conteneurs éphémères et `VACUUM INTO` (`sources.rs`), exécutions, vérification et tâche planifiée (`execution.rs`), index local (`index.rs`), restauration (`restauration.rs`), verrou global et activité (`mod.rs`), routes (`http.rs`) |
| `alertes.rs` | trait `Alerteur` (échecs de sauvegarde, de vérification, de restauration) ; implémentation par les logs |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
