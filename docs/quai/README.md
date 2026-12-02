# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit), le coffre des variables et secrets, le proxy public (`quai-proxy`), le déploiement
(bleu-vert ou recréation, historique, rollback), l'import d'une stack Compose de Dokploy avec l'adoption de ses volumes et réseaux
et la reprise de ses conteneurs service par service, et la section Quai de l'app.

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
| `quai:read` | services, conteneurs, images, volumes, réseaux, routes du proxy, écarts de réconciliation, journal d'audit, métadonnées du coffre et valeurs non secrètes, historique et suivi en direct des déploiements (puis métriques et journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service ; déployer une version, l'annuler avant la bascule, revenir à une version précédente ; reprendre un service à son conteneur d'origine et le lui rendre (takeover, handback) |
| `quai:admin` | déclarer, modifier, supprimer un service ou une route du proxy ; créer un volume ou un réseau, supprimer un volume ; adopter un volume ou un réseau, libérer un volume ; supprimer le conteneur d'origine d'un service (release-origin) ; brouillon, import et écriture du coffre, lecture d'une valeur secrète ; import d'une stack Compose, aperçu compris (il lit des valeurs) (puis sauvegardes, mise à jour de Quai) |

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

Champs facultatifs repris de Compose (absents, le comportement et l'empreinte sont ceux d'avant) :

- durcissement : `cap_drop` (`ALL` admis), `cap_add`, `no_new_privileges`, `read_only` (racine en lecture seule), `tmpfs`
  (`"/tmp"` ou `"/tmp:size=64m,mode=1777"`) ; `user` (`uid`, `uid:gid` ou nom ; root est admis, à éviter) ;
- `files` : fichiers de configuration non secrets (les `configs:` de Compose) `{target, content, mode}` (1 Mio et 32 fichiers au plus,
  `mode` décimal, 292 = 0o444 par défaut). Quai les écrit avant de créer le conteneur dans `QUAI_FICHIERS_DIR/<service>/` (nom tiré du
  hash de la cible, du mode et du contenu : une nouvelle version n'écrase pas le fichier monté par l'ancien conteneur) et les monte en
  lecture seule à `target`, distinct des volumes et tmpfs ; les fichiers qu'aucun conteneur du service ne monte plus sont retirés, le dossier
  avec le service. Un secret va dans le coffre, injecté en `file` ;
- `depends_on` : `[{service, condition}]`, `started` (défaut) ou `healthy`. Les services n'ont pas à exister à l'enregistrement (l'import
  les crée dans n'importe quel ordre) ; au démarrage (start, restart, relance au démarrage de Quai), les dépendances qui ne tournent pas
  sont démarrées d'abord, dans l'ordre (leur état voulu passe à `running`), et chaque condition est attendue : `healthy` lit le
  healthcheck (Docker, ou sonde HTTP/TCP de Quai), au plus 300 s ; sans healthcheck, `healthy` échoue. Cycle, dépendance inconnue ou
  condition non atteinte : `409 dependency_failed`, le service n'est pas démarré ;
- ports : `host_end` et `container_end` publient une plage (`"50000-50100:50000-50100/udp"`), même longueur, 1000 ports au plus ;
- `origin` : `{project, service}` du service Compose d'origine (labels `com.docker.compose.*`) : reconnaît son conteneur d'origine
  (section Reprise) et ajoute l'alias réseau `origin.service` quand il diffère du nom du service ; hors empreinte.

Interpolation : dans `command` et les valeurs de `env`, `${VAR}` est remplacé à la création du conteneur par la valeur que le coffre
injecte au service (`env` ou `file`, propre ou héritée), `$$` donne un `$` ; un `$` seul reste tel quel, `${VAR:-défaut}` est refusé. Une
variable absente fait échouer la création (`400`, la variable est nommée, jamais sa valeur). La définition garde le texte `${VAR}` ; le
détail d'un conteneur (`GET /containers/{id}`) remet `${VAR}` à la place des valeurs dans sa commande. Pour tout conteneur, géré ou non,
une valeur secrète du coffre (4 caractères au moins) y devient `${CLE}` ; pour un conteneur non géré (le redis de Dokploy, dont la
commande porte les mots de passe interpolés par Compose), l'argument qui suit `--requirepass`, `--masterauth`, `--password` ou `--pass`,
un mot de passe d'ACL redis (`>…`, `<…`) et la valeur de `NOM=valeur` quand `NOM` finit par un suffixe secret (`_KEY`, `_SECRET`,
`_TOKEN`, `_PASSWORD`, `_PASS`) deviennent `***`, y compris dans un argument `sh -c`. L'environnement d'un conteneur n'est jamais rendu.

Healthcheck : `["CMD", …]` ou `["CMD-SHELL", "…"]` est le healthcheck de Docker (Quai lit l'état de santé du conteneur) ;
`["HTTP", "<port>", "<chemin>"]` (2xx ou 3xx attendu) et `["TCP", "<port>"]` sont sondés par Quai depuis l'hôte, à l'IP du conteneur,
sans outil dans l'image. Réglages communs : `interval_s` (10), `timeout_s` (5), `retries` (3 échecs de suite), `start_period_s` (0 ;
les échecs n'y comptent pas).

- **Démarrer** : sans conteneur, Quai tire l'image absente, crée les réseaux et volumes nommés absents (étiquetés Quai ; un réseau créé
  ainsi n'est pas `internal`), crée `quai-<service>` (alias `<service>` sur chaque réseau) puis le démarre ; sinon il démarre les
  conteneurs arrêtés du service. Un réseau ou un volume qui existe, étiqueté ou non, `internal` compris, est rejoint ou monté par son
  nom, jamais recréé.
- **Arrêter** : arrêt propre de chaque conteneur du service, avec son délai. **Redémarrer** : redémarrage, ou démarrage si rien ne tourne.
- **Modifier** remplace la définition sans toucher aux conteneurs : ils deviennent « pas à jour » (écart `outdated`) jusqu'au prochain déploiement.
- **Supprimer** est refusé tant qu'un conteneur du service tourne ; les conteneurs arrêtés sont retirés, les volumes gardés.

Une action à la fois par service (verrou par nom). Chaque conteneur créé porte `fr.plbls.quai.gere=true`, `fr.plbls.quai.service=<nom>` et
`fr.plbls.quai.empreinte=<empreinte>`, qui détecte un conteneur créé d'une autre version de la définition (la stratégie, le délai de
drainage, `depends_on` et `origin` n'y entrent pas ; le contenu des `files` y entre) ou avec d'autres valeurs du coffre : l'empreinte inclut un HMAC-SHA256 des variables et secrets injectés (clé,
mode d'injection, valeur), sous une clé dérivée de la clé maîtresse (HKDF) ; elle ne révèle rien des valeurs. Changer une valeur du coffre
rend donc les conteneurs des services concernés « pas à jour », y compris pour une valeur interpolée. Seuls ces conteneurs, et les volumes
étiquetés Quai, sont modifiés ; les autres sont listés et comptés, jamais touchés, sauf le conteneur d'origine d'un service par les
actions explicites de reprise (section Reprise) et un volume adopté puis libéré (section Import).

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

**Historique** (tables `deploiements` et `deploiement_evenements`). Chaque déploiement garde son genre (`kind` : `deployment`, ou
`takeover` pour une reprise, section Reprise), service, image, tag, digest, stratégie, auteur, début et fin, résultat (`running`, `succeeded`, `failed`, `cancelled`), message, bascule faite ou non, et ses évènements : étapes
(`pull`, `create`, `health`, `switch`, `drain`, `stop_old`, `cleanup`, `restore`, `stop_origin`), essais de santé, logs du nouveau conteneur (1000 lignes
au plus), résultat. `GET /services/{name}/deployments` (par pages), `GET …/deployments/{id}` (avec les évènements), et
`GET …/deployments/{id}/events` en SSE (`quai:read`) : l'historique puis le direct, terminé par `event: end`. Un déploiement en cours
quand Quai s'arrête est marqué en échec au redémarrage.

**Rollback.** `POST …/deployments/{id}/rollback` (`quai:operate`) relance un déploiement de la version d'un déploiement réussi (image,
tag et digest épinglé, sans retirer le tag), avec la stratégie actuelle du service ; `rollback_of` le relie à l'original.

**Migrations SQL compatibles N-1.** Les migrations de schéma sont de la responsabilité du service, au démarrage de la nouvelle version.
En bleu-vert l'ancienne version tourne encore sur la base migrée jusqu'à la fin du drainage, et un rollback relance une version
antérieure sans défaire la migration : une migration doit rester lisible et écrivable par la version N-1 (ajouter une colonne nullable ou
avec défaut, une table ; supprimer ou renommer en deux déploiements). Une migration qui casse N-1 impose la stratégie `recreation`.

## Reprise d'un service Compose

Un service qui porte `origin: {project, service}` (posé par l'import) reconnaît son **conteneur d'origine** : un conteneur non géré dont
les labels `com.docker.compose.project` et `com.docker.compose.service` valent `project` et `service` (celui que Dokploy fait tourner).
`GET /services[/{name}]` le rend dans `legacy_containers` (`[{id, name, image, state, status, health, created}]`), `GET /containers` le
marque `legacy_of: <service>`, la réconciliation l'annonce (écart `legacy_running`). Il n'est touché que par les trois actions ci-dessous.

- **Reprendre** : `POST /services/{name}/takeover` (`quai:operate`, journal `service.takeover`) exige un conteneur d'origine et aucun
  conteneur Quai en marche (409 `no_legacy_container`, `already_taken_over`). C'est un déploiement de type `takeover` (`kind`), avec le
  verrou, l'historique, les étapes, le SSE et l'annulation avant la bascule des déploiements, de l'image et du tag de la définition :
  si `image:tag` est déjà sur l'hôte, pas de pull (image privée tirée à la main), sinon pull ; épinglage par digest. Le conteneur Quai a
  les réseaux de la définition et les alias `<service>` et `origin.service` : pendant la cohabitation, l'alias désigne les deux.
  `bleu-vert` : Quai démarre, attend sa santé (healthcheck, sinon en marche), bascule la cible du proxy si le service est routé (étape
  `switch`), puis arrête le conteneur d'origine (SIGTERM, délai d'arrêt du service ; étape `stop_origin`) sans le supprimer.
  `recreation` (service avec état : un volume de données, comme `redis-data` ou `estompe-data`, n'est jamais écrit par deux conteneurs
  à la fois ; ou port publié, tenu par l'origine) : l'origine est arrêtée d'abord, puis Quai crée, démarre et attend sa santé, coupure
  assumée. Santé en échec : le conteneur Quai est arrêté et supprimé ; en bleu-vert l'origine n'a jamais été touchée, en recréation elle
  est redémarrée (étape `restore`). Succès : état voulu `running`, les conteneurs Quai arrêtés d'avant sont supprimés. Tant que Traefik
  tient 443, la cible du proxy n'a d'effet qu'à la bascule finale.
- **Rendre** : `POST /services/{name}/handback` (`quai:operate`, `service.handback`), synchrone : arrête et supprime les conteneurs Quai,
  redémarre le conteneur d'origine, remet la cible du proxy sur son IP (premier réseau de la définition) si le service est routé, état
  voulu `stopped`. Même ordre que la reprise : `bleu-vert` redémarre l'origine avant d'arrêter Quai (sans drainage), `recreation`
  arrête Quai d'abord. Refusé sans conteneur d'origine (409 `no_legacy_container`) ou pendant une opération (409 `deployment_in_progress`).
- **Libérer** : `POST /services/{name}/release-origin` (`quai:admin`, `service.release_origin`), fin de migration du service : supprime
  le conteneur d'origine arrêté (409 `legacy_running` s'il tourne), ses volumes restent.

Joindre le conteneur : Quai le joint depuis l'hôte par l'IP de son premier réseau (sondes HTTP et TCP, proxy). Un réseau `internal`
(le `redis` du compose) n'est pas joignable de l'hôte : l'import met `default` en tête et les réseaux internes en dernier ; un service
dont tous les réseaux sont internes (redis) ne peut avoir ni route ni sonde HTTP ou TCP, seulement un healthcheck `CMD` ou `CMD-SHELL`.

## Import depuis Dokploy

`POST /import/compose/preview` puis `POST /import/compose` (`quai:admin`, l'aperçu compris : il lit des valeurs) reprennent une stack
Compose : celle de Dokploy ([`deploy/docker-compose.yml`](../../deploy/docker-compose.yml)) ou un compose de `plbls.fr-infra` (avec
`prefix`). Corps : `{compose, project, env, from_containers, prefix}` ; `project` est le projet Compose des conteneurs
(`com.docker.compose.project`, celui que Dokploy passe à `docker compose -p`), `name:` du compose par défaut ; `env` est le `.env` que
Dokploy écrit (références Vault résolues). Sauf `from_containers: false`, Quai lit aussi l'environnement et les labels des conteneurs du
projet qu'il ne gère pas (`inspecter` du moteur). L'aperçu n'écrit rien ; un test importe le compose du dépôt de bout en bout.

**Lecture du compose.** YAML, ancres et clés de fusion `<<` appliquées (`x-durci`, `x-lecture-seule`). Interpolation de Compose
(`${VAR}`, `$VAR`, `${VAR:-défaut}`, `${VAR-défaut}`, `${VAR:?message}`, `${VAR:+texte}`, `$$`) avec les valeurs du `.env` collé, puis
celles des conteneurs. Dans `command` et `environment`, une variable qui a une valeur reste `${VAR}` dans la définition (sa valeur va au
coffre, Quai l'interpole à la création) ; sans valeur, un défaut `:-` est écrit tel quel, une variable `:?` reste `${VAR}` et doit être
saisie dans le coffre. Partout ailleurs (image et tag, volumes, ports, `user`, noms de réseaux, healthcheck, `configs`, labels), la
variable est résolue à l'import (`${GATEWAY_TAG:-latest}`, `${ENTRACTE_MEDIAS:-/srv/medias}`, `MEDIAS_NETWORK`) ; une `:?` sans valeur
y met le service en erreur, une variable secrète aussi (Quai ne l'interpole pas là, sa valeur entrerait dans la définition).

| Compose | Définition Quai |
|---|---|
| `image: nom:tag@sha256:…` | `image` et `tag` (`latest` sans tag) ; le digest n'est pas repris (note) : la définition porte un tag, chaque déploiement épingle le digest qu'il tire |
| `command` (liste, ou texte découpé comme par un shell), `environment` (objet ou liste ; `CLE` seule : `${CLE}` si elle a une valeur) | `command`, `env` |
| `restart` (absent : `no`, comme Compose ; `on-failure:N` sans le nombre), `stop_grace_period` | `restart`, `stop_timeout_s` |
| `cap_drop`, `cap_add`, `security_opt: [no-new-privileges:true]`, `read_only`, `tmpfs`, `user` | mêmes champs |
| `healthcheck` (`test` texte : `CMD-SHELL` ; durées `10s`, `1m30s`, `500ms` arrondies à la seconde ; défauts de Compose 30 s, 30 s, 3) | `healthcheck` |
| `depends_on` (liste, ou `condition` : `service_healthy` → `healthy`, sinon `started`) | `depends_on` |
| `configs` dont la déclaration a un `content` (interpolé) | `files` (`mode` octal) |
| `ports` courts (`127.0.0.1:7421:8080`, `7881:7881`, `50000-50100:50000-50100/udp`) ou longs ; IP `0.0.0.0` par défaut, comme Compose | `ports`, plages en `host_end`/`container_end` |
| `volumes` : nommé (`<projet>_<volume>`, ou `name:` ; externe : son nom), chemin absolu de l'hôte, `type: tmpfs` | `volumes` (`read_only` pour `:ro`), `tmpfs` |
| `networks` (absent : `default`) : interne au projet `<projet>_<réseau>` (ou `name:`), `external` : `name:` résolu ou la clé | `networks`, `default` en tête, les réseaux `internal` en dernier (le premier sert à joindre le conteneur depuis l'hôte) |
| service et projet | `origin: {project, service}` |

`expose` est ignoré (note : sur un réseau Docker, tous les ports d'un conteneur sont joignables). Tout autre champ non pris en charge
(`container_name`, `entrypoint`, `secrets`, labels autres que Traefik, options d'un réseau de service, `build` sans image…) produit un
avertissement nominatif `{service, field, message}` ; rien n'est ignoré en silence. Nom : le service `auth-gateway` donne le service Quai
`<prefix>auth-gateway` (minuscules, `_` et `.` changés en `-`) ; un nom invalide ou `commun` met le service en erreur (choisir un `prefix`).

**Services.** Chaque service est `new`, `same`, `different` (`differences : [{field, current, proposed}]` ; la stratégie et le délai de
drainage du service existant sont gardés, sauf la stratégie si le compose publie des ports) ou `error` (`errors`). Décision par défaut :
`create` pour un nouveau, `skip` sinon (`update` remplace la définition).

**Routes.** Labels Traefik du compose et des conteneurs du projet (Dokploy pose ceux de ses domaines sur les conteneurs, pas dans le
compose) : règle de `traefik.http.routers.<r>.rule` (`Host`, plusieurs hôtes ou `||`, au plus un `PathPrefix`, `&&`, parenthèses) et port
de `traefik.http.services.<s>.loadbalancer.server.port` (le service du routeur, ou le seul déclaré). Une route Quai par (domaine,
préfixe) ; les routeurs `web` et `websecure` de Dokploy n'en font qu'une. Autre critère, négation, middleware (sauf `redirect-to-https`),
routeur TCP ou UDP : avertissement. Route existante identique : `same` ; vers un autre service ou port : `conflict`, jamais modifiée.

**Réseaux et volumes.** Nom Docker réel et `exists` (lu par le moteur, `null` sans Docker) : un réseau ou un volume qui existe est
rejoint ou monté par son nom, pas recréé. **Adoption** : Docker ne réétiquette pas un volume ni un réseau, Quai tient la table
`ressources_adoptees` (genre, nom, date, auteur, date de libération). `POST /import/compose` adopte, dans sa transaction, chaque réseau et
volume du compose qui existe sans étiquette Quai (`adopted: {networks, volumes}` dans la réponse) ; `POST /volumes/{name}/adopt` et
`POST /networks/{name}/adopt` (`quai:admin`, `volume.adopt`, `network.adopt`) le font à la main (404 inconnu, 409 `already_managed` si
étiqueté Quai), pour un réseau externe (`postgres-net`, `dokploy-network`, réseau média) comme pour un autre. Un adopté est rendu
`managed: true` avec `adopted: {at, by: {sub, name}, released_at}` par `GET /volumes` et `GET /networks`, et utilisé tel quel. Sa
suppression reste refusée (409 `adopted`, la donnée vient de Dokploy) jusqu'à `POST /volumes/{name}/release` (`volume.release`, 409
`not_adopted`) ; adopter à nouveau le protège à nouveau. Quai ne supprime jamais de réseau.

**Variables.** Sources : le `.env` collé (même parseur que l'import du coffre), puis l'environnement des conteneurs du projet (sauf les clés
de leur propre `environment:`, et celles qui ne figurent ni dans le compose, ni dans un catalogue, ni dans le collage : listées en note,
par exemple `PATH` de l'image). Valeur : celle du `.env`, sinon celle du conteneur (`differs` quand les deux diffèrent, sans montrer les
valeurs) ; une référence `${{vault.…}}` non résolue prend la valeur du conteneur, sinon reste à trancher. Catalogue embarqué au build :
[`deploy/.env.example`](../../deploy/.env.example) (variables communes) et chaque `deploy/<projet>/.env.example`, avec la table projet →
service (`security` → `auth-gateway`, `aegis`, `entracte` → `entracte-api`, `sillon` → `sillon-api`, `sablier` → `sablier-api`,
`tirelire` → `tirelire-api`, `regie` → `regie-api`, `estompe` → `estompe-api`), les lecteurs en plus que ces fichiers décrivent
(`AEGIS_TOKEN_*` par aegis ; `ENTRACTE_SERVICE_TOKEN`, `SILLON_SERVICE_TOKEN`, `SABLIER_ESTOMPE_TOKEN` par `estompe-api`) et
[`plbls.env`](../../plbls.env). Lecteurs d'une variable : les services qui la citent dans `command` ou `environment`, le service de son
projet, les lecteurs en plus, et pour une variable commune tous les services en `env_file: .env`. Un seul lecteur : portée de ce service ;
plusieurs (`REDIS_PASSWORD` : `redis` et les backends ; `LIVEKIT_API_SECRET` : `livekit` et `estompe-api`) : portée `commun` et un
héritage par lecteur (`inherit`). `status` : `new`, `changed`, `same` (comparés au coffre après le brouillon de l'appelant), `to_decide`
(`reason` : `reference`, `missing_value`, `unknown` avec les services en `env_file` pour `candidates`), `ignored` (`compose_only` : ne
sert qu'au compose, comme les `*_TAG` ; `in_image` : même valeur que `plbls.env`). Secret : suffixes de l'import du coffre, ou référence
Vault dans un `.env.example`. Une valeur secrète n'est jamais rendue ; les autres le sont, comme à l'import du coffre.
`env_file: .env` donnait tout le `.env` à chaque backend ; avec Quai, un service ne reçoit que ses entrées et les clés communes qu'il
hérite : `services[].variables` (`own`, `inherited`, `receives`) le dit pour chacun.

**Application.** `POST /import/compose` reprend l'analyse avec `decisions` : `services` (`create`, `update`, `skip`) et `variables`
(`commun`, un service existant ou créé, ou `skip` ; par défaut la portée proposée pour `new` et `changed`). Dans une transaction, tout ou
rien : services créés à l'état voulu `stopped` (rien n'est créé ni démarré dans Docker, Dokploy tourne encore) ou remplacés, routes
`new` des services présents après l'import (proxy rechargé), opérations `set` et `inherit` ajoutées au brouillon du coffre de l'appelant :
rien n'est écrit dans le coffre avant `POST /vault/draft/apply`. Refus : `.env` illisible, service en erreur non `skip`, `create` d'un
service existant (409), `update` d'un service absent (404), portée choisie pour une variable sans valeur. Journal : `import.compose`,
cible `compose:<projet>`, services, routes et clés, jamais de valeur. Réimporter la même stack donne tout `same`.

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base), `legacy_running` (le conteneur d'origine Compose du service tourne : service encore servi par Dokploy, voulu arrêté
ou sans conteneur Quai, à la place de `missing` ; ou à côté du conteneur Quai). Le rapport compte `legacy_containers` (conteneurs
d'origine reconnus) à part des `ignored_containers` (les autres non étiquetés). Un conteneur d'origine n'est jamais touché par la
réconciliation, ni par la relance au démarrage. Les écarts sont rendus par la route et écrits dans les logs quand ils changent ; rien n'est corrigé automatiquement,
sauf au démarrage de Quai : après un redémarrage de l'hôte, `/run` est vidé et les fichiers de secrets montés ont disparu, si bien que
Docker ne peut pas relancer les conteneurs qui les montent. Quai réécrit alors les fichiers de secrets et de configuration, puis démarre,
pour chaque service voulu démarré dont aucun conteneur ne tourne, dans l'ordre des `depends_on` et après leurs conditions, son conteneur
le plus récent. Seul ce cas est corrigé (un conteneur arrêté pendant que Quai
tourne reste un écart `stopped`).

## Journal d'audit

Toute requête modifiante qui passe le contrôle des droits est inscrite dans la table `journal`, acceptée ou refusée : quand, qui (`sub`
et nom), action (`service.create`, `service.update`, `service.delete`, `service.start`, `service.stop`, `service.restart`,
`service.recreate`, `service.takeover`, `service.handback`, `service.release_origin`, `volume.create`, `volume.delete`, `volume.adopt`,
`volume.release`, `network.create`, `network.adopt`, `vault.draft.add`, `vault.draft.discard`, `vault.import`,
`vault.apply`, `vault.reveal`, `route.create`, `route.update`, `route.delete`, `deployment.create`, `deployment.rollback`,
`deployment.cancel`, `import.compose`), cible (`service:<nom>`, `volume:<nom>`, `network:<nom>`,
`vault:draft`, `vault:<portée>`, `vault:<portée>/<clé>`, `route:<id>`, `compose:<projet>`), détails (clés et portées, jamais de valeur), résultat et message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

## Section de l'app

Entrée « Quai » du rail de la messagerie, visible seulement avec `quai:read` (`GET /me` de Quai, `QUAI_PUBLIC_URL`) ; `#/quai` ramène à
l'accueil sinon. Les actions sont masquées sans leur permission (l'API refuse de toute façon) : démarrer, arrêter, redémarrer, déployer,
annuler, revenir en arrière, reprendre un service et le rendre à Dokploy avec `quai:operate` ; brouillon, collage `.env`, application et
lecture d'un secret, import Compose et suppression du conteneur Dokploy avec `quai:admin`. Arrêt, retour arrière, lecture d'un secret,
abandon et application du brouillon, application de l'import, reprise, retour à Dokploy et suppression du conteneur Dokploy demandent une
confirmation.
Le domaine de `QUAI_PUBLIC_URL` (`quai-api.plbls.fr`) doit mener à `127.0.0.1:7420` (`plbls.fr-infra`, pas encore fait) ; le
front appelle Quai avec le cookie du gateway (web) ou en Bearer (apps), depuis une origine de `QUAI_ALLOWED_ORIGINS`.

- **Vue d'ensemble** (`#/quai`) : résumé (services en bonne santé, servis par Dokploy, écarts de la réconciliation), un bandeau par écart
  (un seul pour les services encore servis par Dokploy, écart `legacy_running`, qui n'est pas un point à traiter), tableau des services
  (domaines des routes, badge « Dokploy » quand le conteneur d'origine tourne, état d'après les conteneurs et les écarts, tag, stratégie),
  filtre par nom, image ou domaine, lien vers l'import (`quai:admin`). Pas encore de métriques ni de dernière sauvegarde : l'API ne les
  fournit pas.
- **Fiche d'un service** (`#/quai/service/<nom>`) : encart « Conteneur Dokploy » quand le service a un conteneur d'origine (nom, état,
  santé, image ; Reprendre, Rendre à Dokploy, Supprimer le conteneur Dokploy, désactivé tant qu'il tourne), onglets Déploiements
  (déploiement en cours ou choisi, suivi en direct par SSE : étapes, dont « Conteneur Dokploy » pour une reprise, trafic en bleu-vert,
  journal ; déployer un tag, historique où une reprise est libellée « Reprise », retour arrière), Configuration (définition, réseaux
  adoptés marqués, conteneurs), Domaines, Volumes (volumes adoptés marqués), et un lien vers ses variables.
- **Import depuis Dokploy** (`#/quai/import`, `quai:admin`) : compose (collé ou lu d'un fichier local), projet (`plbls` par défaut),
  préfixe, `.env` collé, lecture de l'environnement des conteneurs ; aperçu (services et écarts par champ avec leur décision, routes,
  réseaux et volumes, variables groupées par portée proposée avec leur décision, avertissements par service), application après
  confirmation, puis résumé et lien vers le brouillon du coffre, où rien n'est écrit avant son application. Une saisie modifiée après
  l'aperçu doit être revue avant d'appliquer.
- **Variables et secrets** (`#/quai/coffre[/<portée>]`) : portées à gauche (point = changement en attente dans le brouillon), mode Lignes
  (chaque ligne quittée devient des opérations du brouillon ; un secret inchangé n'est ni lu ni réécrit ; l'œil lit la valeur appliquée
  par `reveal`, après confirmation), mode « Coller un .env » (aperçu, décisions pour les cas à trancher, ajout au brouillon), recherche dans
  tout le coffre, barre du brouillon (tout annuler, revoir et appliquer, avec ou sans redéploiement).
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
| `QUAI_FICHIERS_DIR` | `/var/lib/quai/fichiers` | fichiers de configuration des services (`files`), sous `StateDirectory=quai` ; ailleurs, l'ajouter à `ReadWritePaths` |
| `AEGIS_TOKEN_QUAI` | vide | jeton de l'application `quai` chez aegis (secret) |
| `QUAI_PROXY_CONTROL_SOCKET` | `/run/quai-proxy/controle.sock` | socket de contrôle de `quai-proxy` (lue par les deux binaires) |
| `QUAI_PROXY_KEY_FILE` | `/etc/quai/proxy.key` | clé du proxy quand `CREDENTIALS_DIRECTORY` n'est pas posé (credential `proxy.key`, prioritaire) |
| `QUAI_PROXY_HTTP_ADDR`, `QUAI_PROXY_HTTPS_ADDR` | `0.0.0.0:80`, `0.0.0.0:443` | écoute du proxy sans socket systemd |
| `QUAI_ACME_DIRECTORY` | Let's Encrypt | annuaire ACME, `off` pour n'en demander aucun |
| `QUAI_ACME_EMAIL` | vide | contact du compte ACME |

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
| `etat.rs` | état partagé (configuration, base, moteur, verrous par service, dernier rapport de réconciliation), tâches périodiques |
| `base.rs` | ouverture de la base SQLite et migrations |
| `moteur/` | trait `Moteur` (conteneurs, environnement d'un conteneur inspecté, jamais rendu en JSON, images et digest épinglé, volumes, réseaux, journaux d'un conteneur) ; `docker.rs` par `bollard`, `memoire.rs` pour les tests |
| `services/` | modèle et validation (`mod.rs`, empreinte, interpolation, `SpecConteneur` d'un service), stockage (`depot.rs`), actions (`actions.rs`), ordre et attente des `depends_on` (`dependances.rs`), fichiers de configuration (`fichiers.rs`), conteneurs d'origine Compose, handback et release-origin (`origine.rs`), routes (`http.rs`) |
| `reconciliation.rs` | comparaison base / Docker (`comparer`), tâche périodique, `GET /reconciliation` |
| `ressources.rs` | conteneurs, images, volumes, réseaux |
| `adoption.rs` | volumes et réseaux adoptés (table `ressources_adoptees`), adoption et libération |
| `journal.rs` | journal d'audit (`noter`, `GET /audit`) |
| `coffre/` | clé maîtresse et `quai cle generer` (`cle.rs`), chiffrement (`chiffrement.rs`), modèle et injection effective (`modele.rs`), opérations du brouillon et écarts (`operations.rs`), stockage (`depot.rs`), parseur `.env` et aperçu (`import.rs`), variables et fichiers d'un conteneur (`injection.rs`), masquage de la commande d'un conteneur inspecté (`masquage.rs`), redéploiement après application (`redeploiement.rs`), routes (`http.rs`) |
| `proxy/` | routes et cibles en base (`route.rs`), table de routage (`table.rs`), bascule atomique et drainage (`aiguilleur.rs`), proxy Pingora (`passerelle.rs`), écoute et TLS (`serveur.rs`, `tls.rs`), ACME et `DefiDns` (`acme.rs`), socket de contrôle, rechargement et client `Aiguillage` (`controle.rs`), `basculer` et `drainer` côté API (`cibles.rs`), routes HTTP (`http.rs`), configuration du binaire (`config.rs`) ; binaire `src/bin/quai-proxy.rs` |
| `deploiement/` | modèle, registre des déploiements en cours (annulation, diffusion) et lancement (`mod.rs`), stockage (`depot.rs`), bleu-vert, recréation et reprise d'un service Compose (`execution.rs`), healthchecks et sondes HTTP/TCP (`sante.rs`), `Redeployeur` du coffre selon la stratégie (`redeploiement.rs`), routes et SSE (`http.rs`) |
| `import/` | import d'une stack Compose : lecture du YAML et conversion en définitions (`compose.rs`), interpolation de Compose (`interpolation.rs`), règles et labels Traefik (`traefik.rs`), catalogue embarqué et attribution des variables (`variables.rs`), aperçu et application (`http.rs`) |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
