# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit), le coffre des variables et secrets, le proxy public (`quai-proxy`), le DNS chez
Cloudflare, le déploiement (bleu-vert ou recréation, historique, rollback), le registre GHCR (connexion GitHub, tags, nettoyage des
images) et la section Quai de l'app.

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
| `quai:read` | services, conteneurs, images, volumes, réseaux, routes du proxy, zones et plans DNS, écarts de réconciliation, journal d'audit, métadonnées du coffre et valeurs non secrètes, historique et suivi en direct des déploiements, connexion au registre, images et tags GHCR (puis métriques et journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service ; déployer une version, l'annuler avant la bascule, revenir à une version précédente |
| `quai:admin` | déclarer, modifier, supprimer un service ou une route du proxy, changer l'image d'un service ; poser ou supprimer les enregistrements DNS d'un domaine ; créer un volume ou un réseau, supprimer un volume ; brouillon, import et écriture du coffre, lecture d'une valeur secrète ; connexion au registre, nettoyage des images (puis sauvegardes, mise à jour de Quai) |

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
Unix locale. Il est bâti sur hyper et rustls (sans OpenSSL) : `quai-proxy` accepte lui-même les connexions (sockets systemd), fait la poignée
TLS (`tokio-rustls`), sert HTTP/1.1 et HTTP/2 côté client (`hyper-util`, selon l'ALPN) et relaie en HTTP/1.1 vers l'amont, avec un pool de
connexions par délai de connexion. Les en-têtes de saut (`connection` et ceux qu'il nomme, `keep-alive`, `te`, `transfer-encoding`,
`upgrade` hors websocket…) ne sont pas transmis ; les `cookie` multiples d'une requête HTTP/2 sont joints en un seul. Un websocket
est relayé après le 101 de l'amont, par un tunnel qui se ferme dès qu'un des deux côtés ferme.

**Routes.** Une route (table `routes`, `GET/POST /routes`, `GET/PUT/DELETE /routes/{id}`) relie un domaine et un préfixe de chemin
facultatif (`/api` couvre `/api` et `/api/…`, pas `/apix` ; le plus long préfixe l'emporte, le chemin est transmis tel quel) à un
service et un port interne, avec ses options : taille maximale du corps (10 Mio par défaut, 413 au-delà, annoncée ou reçue), délai
de connexion (5 s) et de lecture (60 s d'inactivité, dans chaque sens, sans effet sur un websocket ouvert), websockets permis (oui) ;
502 si l'amont est injoignable, 504 s'il ne répond pas à temps. Plusieurs domaines par service ; un couple domaine et préfixe n'a qu'une route (409 `route_conflict`) ; la route disparaît avec son service. Pas encore de route joker
(le proxy sait obtenir un certificat joker en DNS-01, mais `domain` refuse `*.`). `POST /routes` et `PUT /routes/{id}` acceptent un
champ `dns` (`{proxied, confirm}`, non stocké) qui pose aussi les enregistrements DNS du domaine (section DNS) ; la route est
enregistrée quoi qu'il arrive au DNS. Chaque route rendue porte `dns` : `{managed, proxied}` si Quai gère le domaine, sinon `null`.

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

Dans le proxy, les mêmes opérations sont `Aiguilleur::basculer` et `Aiguilleur::drainer` ; l'API passe par le trait `Aiguillage`
(`ClientProxy` en production). Socket de contrôle (`QUAI_PROXY_CONTROL_SOCKET`, 0660, groupe `quai`) : une commande JSON par ligne,
`{"command":"reload"}`, `{"command":"drain","target":"<ip>","timeout_ms":…}`, `{"command":"status"}` (routes, cibles, connexions
ouvertes par IP), réponse `{"ok": true, …}` ou `{"ok": false, "error": "…"}`. Le proxy relit aussi la base toutes les 5 s.

**Certificats.** ACME (`instant-acme`), annuaire `QUAI_ACME_DIRECTORY` (Let's Encrypt ; staging pour essayer, `off` en dev) :
HTTP-01, ou DNS-01 pour un joker et pour un domaine dont Quai gère un enregistrement `proxied` (section DNS) ; un certificat par domaine des routes, demandé dès qu'un domaine apparaît, renouvelé à 30 jours de l'expiration (vérification toutes les
6 h, une heure de pause après un échec). Certificats (chaîne et clé) et compte ACME sont chiffrés en base (tables `certificats`,
`acme_comptes`) avec le chiffrement du coffre, sous une clé propre au proxy (`/etc/quai/proxy.key`) : le processus exposé à Internet
ne détient pas la clé maîtresse et ne peut pas lire les secrets des services.

## DNS

Quai pose chez Cloudflare les enregistrements des domaines de ses routes (`api/quai/src/dns/`, trait `FournisseurDns`, implémentation
`Cloudflare` par l'API v4).

**Jeton.** Jeton API Cloudflare limité à `Zone.DNS:Edit` sur les zones utiles, rangé dans le coffre comme secret commun
`QUAI_CLOUDFLARE_API_TOKEN` ([installation](installation.md#jeton-cloudflare)). Il est relu dans le coffre à chaque usage (une
rotation prend effet tout de suite), jamais journalisé ni rendu ; une entrée non secrète est refusée (`dns_token_not_secret`), une
entrée absente laisse le DNS non configuré (`dns_not_configured`). Les erreurs de Cloudflare sont rendues (502 `dns_provider_error`)
sans le jeton.

**IP du serveur.** `QUAI_PUBLIC_IPV4` et `QUAI_PUBLIC_IPV6` (adresses publiques, facultatives) ; si l'une est posée, seules celles-ci
servent. Sinon Quai les détecte par `https://1.1.1.1/cdn-cgi/trace` et `https://[2606:4700:4700::1111]/cdn-cgi/trace` (ligne `ip=`),
résultat gardé 10 minutes ; une famille absente n'est pas une erreur (pas d'AAAA). `GET /dns` rend l'IP et sa source (`config`,
`detected`, `none`), les zones du compte et l'erreur éventuelle de Cloudflare.

**Plan et confirmation.** La zone d'un domaine est celle du compte dont le nom est le plus long suffixe. `GET /dns/domains/{domain}`
calcule sans rien toucher le plan : un A vers l'IPv4 et un AAAA vers l'IPv6 connues, mise à jour de l'enregistrement du même type
s'il existe (contenu ou `proxied` différent ; les doublons du même type sont supprimés), création sinon, suppression d'un CNAME au même
nom. `PUT /dns/domains/{domain}` (`{proxied, confirm}`) l'applique : s'il modifie ou supprime un enregistrement non créé par Quai, il
refuse sans rien toucher (409 `dns_record_unmanaged`) tant que `confirm` n'est pas vrai ; un enregistrement modifié avec confirmation
devient géré. Avertissements : `unmanaged`, `no_ip` (rien à poser), `no_ipv6`, `proxied_http01`. `DELETE /dns/domains/{domain}` ne
supprime que les enregistrements gérés par Quai à ce nom. `GET /dns/zones/{zone}/records` liste une zone, avec pour chaque
enregistrement s'il est géré (`kind` : `domain` ou `acme`) et les services dont une route a ce nom.

**Table locale.** Un enregistrement est géré par Quai s'il figure dans `dns_enregistrements` (zone, identifiant Cloudflare, nom, type,
genre `domaine` ou `acme`, `proxied`) : c'est la source de vérité, le commentaire `géré par Quai` posé chez Cloudflare n'est qu'une
indication pour qui lit la zone. Les routes y lisent leur état DNS sans appeler Cloudflare.

**proxied et choix du défi.** Un domaine `proxied` passe par le proxy de Cloudflare, qui termine TLS devant `quai-proxy` : le
certificat est alors obtenu en DNS-01 (`certificate` du plan). Le proxy choisit DNS-01 pour un joker, ou quand le domaine a un
enregistrement géré `proxied` dans la base partagée ; HTTP-01 sinon.

**DNS-01 par une socket.** `quai-proxy`, exposé à Internet, ne détient ni le jeton ni la clé maîtresse : il demande à Quai de publier
le TXT par la socket Unix `QUAI_DNS_SOCKET` (`/run/quai/dns.sock`, 0660, groupe `quai` ; `RuntimeDirectoryMode=0750` laisse le groupe
traverser `/run/quai`, le dossier des secrets `/run/quai/secrets` reste en 0700, remis à ce mode au démarrage). Une commande JSON par
ligne : `{"command":"publish","name":"_acme-challenge.<domaine>","value":"…"}` (valeur base64url de 43 caractères, nom couvert par une
zone ; TXT de ttl 60, genre `acme`) et `{"command":"retire","name":"…"}` (supprime seulement les TXT `acme` gérés par Quai à ce nom),
réponse `{"ok":true}` ou `{"ok":false,"error":"…"}`. Le proxy (`DefiDnsQuai`) attend 15 s de propagation après la publication.
`QUAI_DNS_SOCKET=off` désactive la socket et DNS-01 (joker refusé, domaine `proxied` en HTTP-01).

## Déploiement

Déclenchement manuel : `POST /services/{name}/deployments {"tag": "…"}` (`quai:operate`) déploie `image:tag` (image de la
définition) en tâche de fond et répond 202 avec le déploiement. Quai tire l'image (avec le jeton du registre pour une image `ghcr.io`,
section Registre) puis l'épingle par son digest (`sha256:…`, digest du registre, à défaut l'identifiant de l'image locale) : le conteneur
est créé depuis `image@digest`, et un tag déplacé ensuite ne change pas la version en place. Avec `"digest": "sha256:…"` (version choisie
dans la liste des tags), Quai part directement de `image@digest`, comme un rollback, et le tag ne sert qu'à l'affichage et à la
définition. La définition (tag) et l'état voulu (`running`) ne sont écrits qu'après un déploiement réussi, suivi du nettoyage des images
du service (section Registre ; étape `prune` quand une image est retirée ou qu'un retrait échoue, sans changer le résultat).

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

## Registre

Connexion de Quai au registre GitHub (`ghcr.io`) par un PAT classique de portée `read:packages` : `PUT /registry {"token", "organization"}`
(`quai:admin` ; organisation `Plblsfr` par défaut, 1 à 39 caractères `[A-Za-z0-9-]`, champs inconnus refusés). Quai vérifie le jeton par
l'API GitHub (`GET /user`, dont le `login` devient `username`, puis `GET /orgs/{org}/packages?package_type=container`) : refus de GitHub
(401, 403, 404) → 422 `registry_refused` avec la raison, GitHub injoignable → 502 `github_unavailable`, coffre non chargé → 503
`vault_unavailable`. Le jeton est chiffré par le coffre (table `registre`, une ligne, clé dérivée de la clé maîtresse sous le domaine
`quai:registre:v1`, hôte en données associées) et n'est rendu par aucune route, ni écrit dans les logs ou le journal. `GET /registry` rend
hôte, organisation, utilisateur, auteur et date du dernier enregistrement, dernier appel réussi à GitHub (`checked_at`) ; `DELETE /registry`
retire la connexion. Requêtes GitHub vers `QUAI_GITHUB_API_URL` (`Authorization: Bearer`, `X-GitHub-Api-Version: 2022-11-28`, sans redirection).

- **Images** : `GET /registry/images` liste les paquets conteneur de l'organisation (100 par page, 10 pages au plus), triés par nom, avec
  l'image `ghcr.io/<organisation en minuscules>/<paquet>` et les services dont la définition l'utilise. Sans connexion : 409 `registry_not_configured`.
- **Association** : `PUT /services/{name}/image {"image"}` (`quai:admin`) remplace la seule image de la définition ; comme une
  modification, les conteneurs deviennent « pas à jour » jusqu'au prochain déploiement.
- **Tags** : `GET /services/{name}/tags` rend les tags de l'image du service si elle est `ghcr.io/<organisation>/<paquet>` (sinon 409
  `not_registry_image`) : une entrée par tag (date de création de la version, digest), de la plus récente à la plus ancienne, versions sans
  tag ignorées, `deployed` pour le digest du dernier déploiement réussi. L'app déploie le tag choisi avec son digest.
- **Tirage authentifié** : tout tirage d'une image `ghcr.io/…` (démarrage, recréation après le coffre, déploiement) passe le jeton à
  Docker (`X-Registry-Auth`) ; les autres images sont tirées sans identifiants.
- **Nettoyage** : `POST /images/prune {"keep", "dry_run"}` (`quai:admin` ; `keep` de 1 à 50, défaut `QUAI_IMAGES_GARDEES`) ne touche que
  les images locales dont le dépôt est l'image d'un service. Gardées pour chaque service : les digests des `keep` derniers déploiements
  réussis, l'image du tag de la définition, toute image utilisée par un conteneur (un refus de Docker la compte gardée). Les références
  (`dépôt:tag`, `dépôt@sha256:…`) sont retirées sans forcer ; les services dont une opération est en cours sont laissés de côté.
  `dry_run` rend la liste sans rien supprimer. Le même nettoyage tourne pour le seul service après chaque déploiement réussi.

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base). Les écarts sont rendus par la route et écrits dans les logs quand ils changent ; rien n'est corrigé automatiquement,
sauf au démarrage de Quai : après un redémarrage de l'hôte, `/run` est vidé et les fichiers de secrets montés ont disparu, si bien que
Docker ne peut pas relancer les conteneurs qui les montent. Quai réécrit alors les fichiers de secrets, puis démarre, pour chaque service
voulu démarré dont aucun conteneur ne tourne, son conteneur le plus récent. Seul ce cas est corrigé (un conteneur arrêté pendant que Quai
tourne reste un écart `stopped`).

## Journal d'audit

Toute requête modifiante qui passe le contrôle des droits est inscrite dans la table `journal`, acceptée ou refusée : quand, qui (`sub`
et nom), action (`service.create`, `service.update`, `service.delete`, `service.start`, `service.stop`, `service.restart`,
`service.recreate`, `volume.create`, `volume.delete`, `network.create`, `vault.draft.add`, `vault.draft.discard`, `vault.import`,
`vault.apply`, `vault.reveal`, `route.create`, `route.update`, `route.delete`, `dns.upsert`, `dns.delete`, `deployment.create`,
`deployment.rollback`, `deployment.cancel`, `service.image`, `registry.update`, `registry.delete`, `images.prune`), cible (`service:<nom>`, `volume:<nom>`, `network:<nom>`,
`vault:draft`, `vault:<portée>`, `vault:<portée>/<clé>`, `route:<id>`, `dns:<domaine>`, `registry:ghcr.io`, `images`), détails (clés et portées, actions DNS, jamais de
valeur ni de jeton), résultat et message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

## Section de l'app

Entrée « Quai » du rail de la messagerie, visible seulement avec `quai:read` (`GET /me` de Quai, `QUAI_PUBLIC_URL`) ; `#/quai` ramène à
l'accueil sinon. Les actions sont masquées sans leur permission (l'API refuse de toute façon) : démarrer, arrêter, redémarrer, déployer,
annuler et revenir en arrière avec `quai:operate` ; brouillon, collage `.env`, application et lecture d'un secret avec `quai:admin`.
Arrêt, retour arrière, lecture d'un secret, abandon et application du brouillon demandent une confirmation.
Le domaine de `QUAI_PUBLIC_URL` (`quai-api.plbls.fr`) doit mener à `127.0.0.1:7420` (`plbls.fr-infra`, pas encore fait) ; le
front appelle Quai avec le cookie du gateway (web) ou en Bearer (apps), depuis une origine de `QUAI_ALLOWED_ORIGINS`.

- **Vue d'ensemble** (`#/quai`) : résumé (services en bonne santé, écarts de la réconciliation), un bandeau par écart, tableau des services
  (domaines des routes, état d'après les conteneurs et les écarts, tag, stratégie), filtre par nom, image ou domaine. Pas encore de
  métriques ni de dernière sauvegarde : l'API ne les fournit pas.
- **Fiche d'un service** (`#/quai/service/<nom>`) : onglets Déploiements (déploiement en cours ou choisi, suivi en direct par SSE : étapes,
  trafic en bleu-vert, journal ; déployer un tag choisi dans la liste du registre ou saisi, historique, retour arrière), Configuration (définition et conteneurs), Domaines, Volumes,
  et un lien vers ses variables.
- **Variables et secrets** (`#/quai/coffre[/<portée>]`) : portées à gauche (point = changement en attente dans le brouillon), mode Lignes
  (chaque ligne quittée devient des opérations du brouillon ; un secret inchangé n'est ni lu ni réécrit ; l'œil lit la valeur appliquée
  par `reveal`, après confirmation), mode « Coller un .env » (aperçu, décisions pour les cas à trancher, ajout au brouillon), recherche dans
  tout le coffre, barre du brouillon (tout annuler, revoir et appliquer, avec ou sans redéploiement).
- **Registre** (`#/quai/registre`) : état de la connexion GitHub, jeton et organisation (admin), images GHCR et services associés,
  association d'une image à un service, nettoyage des images (aperçu puis confirmation).
- **Journal** (`#/quai/journal`) : journal d'audit, filtrable par cible.
- **DNS** (`#/quai/dns[/<zone>]`) : fournisseur, IP du VPS et sa source (configurée, détectée ou inconnue), erreur du fournisseur ; sans
  `QUAI_CLOUDFLARE_API_TOKEN`, un lien vers les variables communes pour créer ce secret. Choix de la zone, tableau de ses enregistrements
  (type, nom, contenu, proxied ou DNS seul, TTL, badge « Quai » pour ceux qu'il gère, services liés), filtre texte et « gérés par Quai seulement ».

L'onglet Domaines de la fiche d'un service montre l'état DNS de chaque route (géré par Quai, proxied ou DNS seul, ou non géré). Avec
`quai:admin` : ajouter un domaine (domaine, préfixe, port) avec création facultative de l'enregistrement DNS, après l'aperçu du plan et de
ses avertissements ; créer, mettre à jour ou retirer l'enregistrement DNS d'une route ; supprimer une route. Remplacer un enregistrement
non géré par Quai, retirer un enregistrement et supprimer une route demandent une confirmation.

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
| `QUAI_IMAGES_GARDEES` | `3` | images gardées par service au nettoyage (1 à 50) : digests des derniers déploiements réussis |
| `QUAI_GITHUB_API_URL` | `https://api.github.com` | API GitHub (registre GHCR) |
| `QUAI_DNS_SOCKET` | `/run/quai/dns.sock` | socket des défis DNS-01, ouverte par Quai, utilisée par `quai-proxy` (`off` : ni socket ni DNS-01) |
| `QUAI_PUBLIC_IPV4`, `QUAI_PUBLIC_IPV6` | vides | IP publiques du serveur pour le DNS ; vides = détection par Cloudflare |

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
| `moteur/` | trait `Moteur` (conteneurs, images, tirage authentifié et digest épinglé, suppression d'une image, volumes, réseaux, journaux d'un conteneur) ; `docker.rs` par `bollard`, `memoire.rs` pour les tests |
| `services/` | modèle et validation (`mod.rs`, empreinte, `SpecConteneur` d'un service), stockage (`depot.rs`), actions (`actions.rs`), routes (`http.rs`) |
| `reconciliation.rs` | comparaison base / Docker (`comparer`), tâche périodique, `GET /reconciliation` |
| `ressources.rs` | conteneurs, images, volumes, réseaux |
| `journal.rs` | journal d'audit (`noter`, `GET /audit`) |
| `coffre/` | clé maîtresse et `quai cle generer` (`cle.rs`), chiffrement (`chiffrement.rs`), modèle et injection effective (`modele.rs`), opérations du brouillon et écarts (`operations.rs`), stockage (`depot.rs`), parseur `.env` et aperçu (`import.rs`), variables et fichiers d'un conteneur (`injection.rs`), redéploiement après application (`redeploiement.rs`), routes (`http.rs`) |
| `proxy/` | routes et cibles en base (`route.rs`), table de routage (`table.rs`), bascule atomique et drainage (`aiguilleur.rs`), relais HTTP et websockets (`passerelle.rs`), écoute et TLS (`serveur.rs`, `tls.rs`), ACME, `DefiDns` et choix du défi (`acme.rs`), client de la socket DNS-01 de Quai (`defi_dns.rs`), socket de contrôle, rechargement et client `Aiguillage` (`controle.rs`), `basculer` et `drainer` côté API (`cibles.rs`), routes HTTP (`http.rs`), configuration du binaire (`config.rs`) ; binaire `src/bin/quai-proxy.rs` |
| `dns/` | trait `FournisseurDns`, zone d'un domaine, jeton lu dans le coffre (`mod.rs`), client Cloudflare (`cloudflare.rs`), fournisseur en mémoire pour les tests (`memoire.rs`), table locale des enregistrements gérés (`depot.rs`), IP publique (`ip.rs`), plan et application (`service.rs`), socket DNS-01 (`defi.rs`), routes (`http.rs`) |
| `deploiement/` | modèle, registre des déploiements en cours (annulation, diffusion) et lancement (`mod.rs`), stockage (`depot.rs`), bleu-vert et recréation (`execution.rs`), healthchecks et sondes HTTP/TCP (`sante.rs`), `Redeployeur` du coffre selon la stratégie (`redeploiement.rs`), routes et SSE (`http.rs`) |
| `registre/` | connexion GHCR, image d'un paquet, identifiants de tirage (`mod.rs`), jeton chiffré en base (`depot.rs`), client de l'API GitHub (`github.rs`), plan de nettoyage (calcul pur) et exécution (`nettoyage.rs`), routes (`http.rs`) |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
