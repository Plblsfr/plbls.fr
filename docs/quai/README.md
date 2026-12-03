# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit), le coffre des variables et secrets, le proxy public (`quai-proxy`), le DNS chez
Cloudflare, le déploiement (bleu-vert ou recréation, historique, rollback), le registre GHCR (connexion GitHub, tags, nettoyage des
images), l'import d'une stack Compose de Dokploy avec l'adoption de ses volumes et réseaux et la reprise de ses conteneurs service par
service, les sauvegardes chiffrées vers un stockage S3, la surveillance (métriques de l'hôte et des conteneurs, santé des services,
exposition Prometheus facultative), les alertes (règles, anti-bruit, silences, canaux webhook, Discord, ntfy, e-mail et push
Estompe, vérification de mise à jour de Quai) et la section Quai de l'app.

| Où | Quoi |
|---|---|
| `api/quai` | API Rust (axum), binaires `quai` et `quai-proxy`, membre du workspace Cargo ; base SQLite locale |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/quai/quai.service`](../../deploy/quai/quai.service), [`quai.socket`](../../deploy/quai/quai.socket) | unités systemd de l'hôte |
| [`deploy/quai/quai-proxy.service`](../../deploy/quai/quai-proxy.service), [`quai-proxy.socket`](../../deploy/quai/quai-proxy.socket) | unités du proxy public (80 et 443) |
| [`packages/quai-ui`](../../packages/quai-ui/README.md) | écrans Svelte de Quai, partagés par la section d'Estompe et la console locale (interface d'injection de l'hôte) |
| `web/estompe/src/sections/quai/` | section Quai de l'app (web, PWA, Windows, Android) : adaptateur d'Estompe (`adaptateur.ts`) et cadre de la section |
| `web/quai-console` | [console locale](#console-locale) : app Vite + Svelte autour des mêmes écrans, construite puis embarquée dans le binaire `quai` |
| [`deploy/quai/.env.example`](../../deploy/quai/.env.example) | secrets ; valeurs non secrètes dans [`plbls.env`](../../plbls.env) (section Quai) |
| [`installation.md`](installation.md) | installation sur le VPS depuis une release signée, mise à jour, retour arrière, publication d'une version |
| [`migration.md`](migration.md) | passage de Dokploy, Portainer et Traefik à Quai |

## Permissions

Déclarées à aegis par manifeste (application `quai`, jeton `AEGIS_TOKEN_QUAI`, renvoyé toutes les 10 minutes), fermées par défaut et
indépendantes : aucune n'entraîne l'autre, un compte d'administration reçoit les trois.

| Permission | Ouvre |
|---|---|
| `quai:read` | services, conteneurs, images, volumes, réseaux, routes du proxy, zones et plans DNS, écarts de réconciliation, journal d'audit, métadonnées du coffre et valeurs non secrètes, historique et suivi en direct des déploiements, connexion au registre, images et tags GHCR, destination (sans secret), cibles, exécutions, instantanés et restaurations des sauvegardes, métriques de l'hôte et des services, santé des services, alertes en cours et historique, règles d'alerte, silences, dernière version de Quai publiée (puis journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service ; déployer une version, l'annuler avant la bascule, revenir à une version précédente ; reprendre un service à son conteneur d'origine et le lui rendre (takeover, handback) ; lancer une sauvegarde, vérifier un instantané, resynchroniser l'index des instantanés ; accuser réception d'une alerte, mettre en silence et lever un silence, vérifier la dernière version de Quai |
| `quai:admin` | déclarer, modifier, supprimer un service ou une route du proxy, changer l'image d'un service ; poser ou supprimer les enregistrements DNS d'un domaine ; créer un volume ou un réseau, supprimer un volume ; adopter un volume ou un réseau, libérer un volume ; supprimer le conteneur d'origine d'un service (release-origin) ; brouillon, import et écriture du coffre, lecture d'une valeur secrète ; import d'une stack Compose, aperçu compris (il lit des valeurs) ; connexion au registre, nettoyage des images ; destination et cibles des sauvegardes, lecture de la clé de backup, restauration ; règles et canaux d'alerte (lecture des canaux comprise), test d'envoi d'un canal (puis mise à jour de Quai) |

Chaque route relève d'une permission ou d'une exception motivée (`GET /healthz`, `GET /me`, les fichiers statiques de la console et `GET /console/status`, `GET /metrics` : jeton Prometheus dédié, voir [Surveillance](#surveillance)) : la table des routes l'impose
(`api/quai/src/routes.rs`) et un test parcourt toutes les routes (401 sans session ou avec une session invalide, 403 sans la permission,
y compris pour un compte qui a les deux autres). `GET /me` rend `permissions: {read, operate, admin}`. aegis injoignable : 503
`aegis_unavailable` sur les routes soumises à une permission ; `GET /me` répond quand même, droits faux. Sans `AEGIS_TOKEN_QUAI`, tout est refusé.

Authentification : cookie de session du gateway (`__Secure-plbls_sid`) ou `Authorization: Bearer`, vérifié par `GET /auth/me` du gateway
(cache de 30 s, droits aussi gardés 30 s au plus). Requête modifiante avec cookie : `Origin` dans `QUAI_ALLOWED_ORIGINS`, sinon 403
`bad_origin` ; CORS avec identifiants pour ces seules origines.

## Console locale

Interface de secours servie par Quai lui-même (`GET /console`), pour configurer le serveur sans Estompe, gateway, Keycloak ni aegis :
premier démarrage sur un VPS neuf, ou panne de ces services. Elle appelle l'API ci-dessous avec un jeton de console et a les trois permissions.

- **Ouverture automatique** : la console est fermée tant que la gateway (`QUAI_GATEWAY_URL`, `GET /auth/me` répond 200, 401 ou 403) et
  aegis (`GET /health`) répondent, car Estompe peut alors piloter Quai ; Quai les sonde toutes les 15 s (5 s de délai) et la rouvre
  dès que l'un d'eux est injoignable. Elle est aussi ouverte sans aegis configuré (`AEGIS_TOKEN_QUAI` absent), et dès le démarrage en
  attendant la première sonde. Fermée, le jeton de console reçoit 403 `console_closed`, avec `reason` et `message` ; un jeton invalide
  reste 401 `unauthorized`. `QUAI_CONSOLE_TOKEN_FILE=off` la ferme toujours.
- **Ouverture forcée** : `sudo quai console ouvrir [--duree 1h] [<chemin du jeton>]` l'ouvre même si la gateway et aegis répondent,
  pour une durée de 1 min à 24 h (`30m`, `1h`, `2h30m` ; 1 h par défaut). `sudo quai console fermer` lève l'ouverture forcée : retour au
  mode automatique. L'échéance est écrite à côté du jeton (`/etc/quai/console.ouverture`, `{"until": …}`, 0644, sans secret), relue
  à chaque requête : aucun redémarrage. Chemin du jeton par défaut : `QUAI_CONSOLE_TOKEN_FILE`, sinon `/etc/quai/console.hash`.
- **État** : `GET /console/status`, public et sans secret, rend `{open, reason, message, forced_until, checked_at, gateway, aegis, token, estompe}`
  (`reason` : `connected`, `gateway_unreachable`, `aegis_unreachable`, `aegis_not_configured`, `probing`, `forced`, `disabled` ;
  `estompe` : `QUAI_ESTOMPE_PUBLIC_URL`, une des origines de `QUAI_ALLOWED_ORIGINS`, ou `null`) ; la console l'affiche avant la connexion
  pour dire pourquoi elle est ouverte ou fermée, et, fermée, renvoie vers la section Quai d'Estompe (`<estompe>/#/quai`).
- **Jeton** : `sudo quai console jeton /etc/quai/console.hash` affiche une fois un jeton `qc_…` (256 bits) et n'écrit que son
  empreinte SHA-256 (0644, sans valeur secrète). Le relancer change le jeton et révoque l'ancien ; supprimer le fichier ferme la console.
  Le fichier est relu à chaque requête : aucun redémarrage.
- **Accès direct seulement** : le jeton n'est accepté que d'un pair en boucle locale et sans en-tête de relais (`X-Forwarded-For`,
  `X-Real-IP`, `Forwarded`, `Via`). `quai-proxy` et Traefik en posent toujours : à travers `quai-api.plbls.fr`, 401 `console_local_only`.
  On y accède par un tunnel SSH : `ssh -L 7420:127.0.0.1:7420 <vps>` puis `http://127.0.0.1:7420/console`.
- **Traçabilité** : les actions sont au journal d'audit sous `sub` `console`, nom « console locale ». Chaque ouverture ou fermeture
  y est notée par Quai (`sub` `quai`, actions `console.open` et `console.close`, cible `console`, raison et sondes en détails), au plus
  15 s après le changement. Le jeton reste dans le `sessionStorage` de l'onglet.
- **Interface** : `web/quai-console`, app Vite + Svelte (même version de Svelte qu'Estompe), espace npm du dépôt. Elle monte les écrans
  de [`@plbls/quai-ui`](../../packages/quai-ui/README.md) (vue d'ensemble, services avec leur création et leur modification, déploiements, logs, métriques, coffre, registre, DNS,
  sauvegardes, sondes, alertes, journal, import) avec son hôte (`src/lib/hote.ts`) : client `fetch` en Bearer `qc_…` (jeton gardé en
  `sessionStorage`), les trois permissions, navigation par `#/<section>/<id>`, notifications, confirmations et composants à elle ; une
  réponse 403 `console_closed` ramène à l'écran « console fermée », relu toutes les 15 s. `@plbls/ui` en copie (`src/vendor/plbls-ui`,
  `scripts/sync-ui.mjs`), polices `@fontsource` emballées par Vite : aucune ressource externe.
  Dev : `just quai-console-dev` (Vite sur `http://localhost:5173/console/`, API relayée sans en-tête de relais vers `QUAI_URL`, par défaut
  le Quai de `just quai-dev-run`, ou `http://127.0.0.1:7420` par un tunnel SSH). Build : `just quai-console-build` (`npm run build` de
  l'espace) ; `just quai-build` construit la console puis Quai en release, et échoue si elle manque (`QUAI_CONSOLE_REQUISE=1`).
- **Fichiers** : le build de `web/quai-console` (`web/quai-console/dist/`, `just quai-console-build`) est embarqué dans le binaire à la
  compilation (`api/quai/build.rs`) et servi sous `/console/…` : type MIME selon l'extension, `assets/` (noms hachés)
  en `Cache-Control: public, max-age=31536000, immutable`, le reste en `no-cache` ; un chemin inconnu sans extension hors `assets/` rend la
  page (navigation de l'app). Sans build à la compilation (`cargo test`, dev), une page « console non construite » le remplace ; les
  releases l'embarquent toujours (`quai-livraison.yml` construit la console avant `cargo zigbuild`, compile avec `QUAI_CONSOLE_REQUISE=1`
  et vérifie que le binaire contient son script, pas la page de remplacement). `build.rs` ne surveille que `web/quai-console/dist` (créé vide
  s'il manque, pour qu'un build ultérieur relance la compilation sans recompiler Quai à chaque fois) : ni les sources ni `node_modules`. CSP `default-src 'none'`, `script-src 'self'`, `style-src 'self'`, `font-src 'self'`, `img-src 'self' data:`,
  `connect-src 'self'`, `frame-ancestors 'none'` : ni script ni style en ligne, aucune ressource externe.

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

**Dump d'initialisation PostgreSQL** (hors définition, `GET`/`PUT`/`DELETE /services/{name}/init-dump`, `quai:admin`). Le fichier SQL
d'un `pg_dumpall` (toutes les bases, les rôles et leurs mots de passe, dont le hash est copié tel quel) ou d'un `pg_dump` au format
texte, éventuellement gzip, est reçu en flux dans `QUAI_DUMPS_DIR/<service>/` (dossier 0700, fichier 0444, `QUAI_DUMP_MAX_MIB` au plus)
et vérifié : gzip relu entier, format custom (`-Fc`) et fichier binaire refusés. À chaque création de conteneur, Quai monte le dump en
lecture seule dans `/quai-init/` et le script `/docker-entrypoint-initdb.d/00-quai-dump.sh`. L'image officielle de PostgreSQL ne lance
ce script que sur un dossier de données vide (premier démarrage) : il rejoue le dump par `psql -v ON_ERROR_STOP=1` en `POSTGRES_USER`,
après avoir retiré la ligne `CREATE ROLE <POSTGRES_USER>;` que `pg_dumpall` écrit et qui ferait échouer la restauration. Le
superutilisateur reprend le mot de passe du dump ; `POSTGRES_DB` ne doit pas nommer une base du dump. Une restauration en échec laisse
un dossier de données initialisé, que l'image ne réinitialise plus : le vider avant de redémarrer. Supprimer le dump une fois la base
créée ; il est retiré avec le service. Journal : `service.init_dump`, `service.init_dump.delete`.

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
- **Écrans** (section d'Estompe et console) : « Nouveau service » (vue d'ensemble, `quai:admin`) envoie `POST /services` puis ouvre la fiche, et
  démarre le service si on l'a demandé (`quai:operate`) ; « Modifier » (fiche, `quai:admin`) pré-remplit le même formulaire par `GET` et envoie
  `PUT /services/{name}` (définition complète, nom fixe ; l'état voulu n'en fait pas partie, il suit Démarrer et Arrêter). Les champs absents de la
  définition lue ne sont pas renvoyés ; `origin` est gardée. Les secrets restent dans le coffre, jamais dans `env`.
  « Partir d'un docker compose », en tête du formulaire : un compose entier ou le bloc d'un seul service (complété en `services:`), un
  projet et un `.env` facultatifs passent par `POST /import/compose/preview` (`from_containers: false`, aucune écriture), puis
  « Pré-remplir » remplace le formulaire par la définition proposée du service choisi (le nom est gardé en modification), avec ses
  avertissements et les `${VAR}` à mettre dans le coffre. « Importer tout le compose » ouvre l'import avec le même collage.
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

**Injection.** Un service reçoit ses propres entrées et les clés communes qu'il déclare hériter (table `heritages`) : une clé de
`commun` n'est donnée à aucun service tant qu'il n'en hérite pas, et `${VAR}` dans sa définition ne lit que ces entrées ; sa propre entrée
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
propriétaire (0400 ; 0440 toléré pour un credential systemd, que systemd expose en lecture pour le groupe du service, jamais en
écriture pour le groupe ni en lecture pour les autres). Même règle pour la clé du proxy. L'unité la passe par `LoadCredential=master.key:/etc/quai/master.key` : le fichier reste à root (0400), systemd le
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

**Volumes en bleu-vert.** Les deux versions montent les mêmes volumes pendant la bascule. Un volume en écriture doit donc être marqué
`shared: true` (« Partagé entre versions » dans le formulaire), sinon la définition est refusée à l'écriture comme au déploiement :
un cache, des fichiers temporaires ou une base SQLite (verrous de fichiers partagés sur un même hôte, migrations compatibles N-1) le
supportent ; les fichiers d'un serveur de base de données (PostgreSQL, Redis, MySQL) jamais, son verrou ne protège pas d'un second
serveur dans un autre conteneur. Un volume en lecture seule est toujours permis. `shared` n'entre pas dans l'empreinte ; l'import le
reprend du service existant, et repasse en `recreation` un service existant `bleu-vert` dont un volume en écriture ne l'a pas.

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
  d'échec (une reprise impossible fait échouer l'élément et s'écrit en erreur dans les logs). Le volume est choisi par son nom, sans
  condition d'étiquette : un volume adopté depuis Dokploy (`plbls_redis-data`, `plbls_estompe-data`) se sauvegarde comme un volume de
  Quai, avant comme après la reprise de ses services. Tant que le conteneur d'origine Compose le monte, il n'est pas mis en pause (seuls
  les conteneurs gérés par Quai le sont) : l'archive est prise à chaud ; après la reprise, `pause` s'applique au conteneur de Quai.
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

**Alertes.** Chaque échec d'exécution, de vérification ou de restauration est signalé au [moteur d'alertes](#alertes) (règle
`backup_failed`) et écrit en erreur dans les logs (`alerte : …`).

**Restauration** (`POST /backups/snapshots/{id}/restore`, `quai:admin`, 202, table `sauvegarde_restaurations`, `GET /backups/restores`).
Double confirmation : `{"element": "<nom>", "mode": "original" | "copy", "copy_name"?, "confirm": true, "confirm_name": "<nom>"}`,
sinon 400 `confirmation_required`. L'élément est d'abord reconstitué dans `QUAI_BACKUP_DIR/restaurations/<id>/` (blocs vérifiés).

- `postgres` : vers la base d'origine (`createdb` si elle manque, puis `pg_restore --clean --if-exists`), ou vers une copie (`createdb`
  d'une base neuve `<base>_restauree_<AAAAMMJJHHMM>` ou `copy_name`, puis `pg_restore`). Connexion et mot de passe : ceux de la cible
  postgres du même nom (supprimée : restauration impossible).
- `volume` : vers l'origine (refusé si un conteneur hors des services Quai le monte et tourne ; les services Quai qui le montent sont
  arrêtés sous leur verrou, le volume est vidé puis l'archive extraite, et ils sont redémarrés même en cas d'échec ; volume absent :
  créé) ou vers un volume neuf `<volume>-restaure-<AAAAMMJJHHMM>` (ou `copy_name` ; refusé s'il existe). Un volume adopté se restaure
  de même : refusé tant que le conteneur d'origine Compose qui le monte tourne ; il reste adopté après la restauration.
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

## Registre

Connexion de Quai au registre GitHub (`ghcr.io`) par un PAT classique de portée `read:packages` : `PUT /registry {"token", "organization"}`
(`quai:admin` ; organisation `Plblsfr` par défaut, 1 à 39 caractères `[A-Za-z0-9-]`, champs inconnus refusés). Quai vérifie le jeton par
l'API GitHub (`GET /user`, dont le `login` devient `username`, puis les paquets conteneur du propriétaire) : `organization` peut être
une organisation (`/orgs/{org}/packages`) ou un compte utilisateur, celui du jeton (`/user/packages`, paquets privés compris) ou un autre
(`/users/{nom}/packages`), essayés dans cet ordre à chaque appel ; refus de GitHub
(401, 403, 404) → 422 `registry_refused` avec la raison, GitHub injoignable → 502 `github_unavailable`, coffre non chargé → 503
`vault_unavailable`. Le jeton est chiffré par le coffre (table `registre`, une ligne, clé dérivée de la clé maîtresse sous le domaine
`quai:registre:v1`, hôte en données associées) et n'est rendu par aucune route, ni écrit dans les logs ou le journal. `GET /registry` rend
hôte, organisation, utilisateur, auteur et date du dernier enregistrement, dernier appel réussi à GitHub (`checked_at`) ; `DELETE /registry`
retire la connexion. Requêtes GitHub vers `QUAI_GITHUB_API_URL` (`Authorization: Bearer`, `X-GitHub-Api-Version: 2022-11-28`, sans redirection).

- **Images** : `GET /registry/images` liste les paquets conteneur du propriétaire (100 par page, 10 pages au plus), triés par nom, avec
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

## Reprise d'un service Compose

Un service qui porte `origin: {project, service}` (posé par l'import) reconnaît son **conteneur d'origine** : un conteneur non géré dont
les labels `com.docker.compose.project` et `com.docker.compose.service` valent `project` et `service` (celui que Dokploy fait tourner).
`GET /services[/{name}]` le rend dans `legacy_containers` (`[{id, name, image, state, status, health, created}]`), `GET /containers` le
marque `legacy_of: <service>`, la réconciliation l'annonce (écart `legacy_running`). Il n'est touché que par les trois actions ci-dessous.

- **Reprendre** : `POST /services/{name}/takeover` (`quai:operate`, journal `service.takeover`) exige un conteneur d'origine et aucun
  conteneur Quai en marche (409 `no_legacy_container`, `already_taken_over`). C'est un déploiement de type `takeover` (`kind`), avec le
  verrou, l'historique, les étapes, le SSE et l'annulation avant la bascule des déploiements, de l'image et du tag de la définition :
  si `image:tag` est déjà sur l'hôte, pas de pull, sinon pull (authentifié pour `ghcr.io`, voir [Registre](#registre)) ; épinglage par digest. Le conteneur Quai a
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

## Surveillance

Tâche périodique (toutes les `QUAI_METRIQUES_SECONDES`, 10 s) : un échantillon de l'hôte et des conteneurs qui tournent, gardé en
mémoire (le dernier seulement), puis agrégé en base dans la même transaction, sans échantillon brut stocké : table `metriques_minute`
(moyenne, maximum et nombre d'échantillons par série et par minute, 48 h) et `metriques_heure` (par heure, 30 jours), purgées à chaque
tour avec les évènements de plus de 30 jours.

- **Hôte** (trait `LecteurHote` : `/proc` et `statvfs` sous Linux, lecteur simulé dans les tests) : CPU par différence de `/proc/stat`,
  charge (`/proc/loadavg`), mémoire utilisée (totale moins disponible) et swap (`/proc/meminfo`), disques des points de montage de
  `QUAI_METRIQUES_DISQUES` (un par système de fichiers, chemins absents ignorés ; occupé et pourcentage comme `df`), réseau (`/proc/net/dev`,
  hors `lo`, `veth*`, `docker*` et `br-*` pour ne pas compter deux fois le trafic des conteneurs ; débits par différence). L'unité systemd ne
  pose donc pas `ProcSubset=pid`, qui masquerait ces fichiers.
- **Conteneurs** : statistiques Docker sans flux (`stream=false`, `one-shot`), CPU calculé comme `docker stats` (temps CPU du conteneur sur
  temps système, fois le nombre de cœurs : 100 % = un cœur) par différence avec l'échantillon précédent, mémoire hors cache (`usage` moins
  `inactive_file`), limite, octets réseau et disque (débits par différence). Un conteneur compte pour son service par le label Quai, ou
  comme conteneur d'origine Compose tant qu'il tourne ; un service additionne ses conteneurs.
- **Santé** (`GET /services/{name}/health`, lue dans Docker à l'appel) : statut (`running`, `starting`, `unhealthy`, `restarting`,
  `stopped`, `missing`), `RestartCount`, `OOMKilled`, dernier code de sortie par conteneur, et depuis la base les derniers OOM et
  redémarrages détectés. Un redémarrage est détecté quand le `RestartCount` d'un conteneur augmente d'un tour à l'autre, un OOM quand
  `OOMKilled` passe à vrai ou change de date d'arrêt : un conteneur relancé par Docker avant le tour suivant laisse un redémarrage, pas
  forcément un OOM.
- **Évènements** (table `surveillance_evenements`) : `oom`, `restart`, `threshold` (CPU, mémoire ou disque de l'hôte au-dessus de
  `QUAI_SEUIL_CPU`, `QUAI_SEUIL_MEMOIRE`, `QUAI_SEUIL_DISQUE` pendant 60 s), `recovered` (revenu dessous). Chacun est diffusé sur le canal
  `Surveillance::abonner()` (`tokio::sync::broadcast`) et passé à l'`Alerteur` (genres `oom`, `restart`, `threshold` ; un retour sous
  le seuil n'est pas une alerte) ; le [moteur d'alertes](#alertes) ne retient que `oom` et `restart` (règle `container_restart`) et relève
  lui-même mémoire et disques, avec ses propres seuils.
- **API** (`quai:read`) : `GET /metrics/host` et `GET /services/{name}/metrics` rendent le dernier échantillon (`current`) et les séries
  agrégées de `range` (`1h`, `6h` : à la minute ; `24h` : 5 min ; `48h` : 10 min ; `7d` : à l'heure ; `30d` : 3 h), `GET /metrics/host`
  aussi les seuils, les derniers évènements de l'hôte (`events`) et ceux de toutes les cibles (`recent_events` : hôte, services, sondes).
- **Prometheus** : `GET /metrics` (format texte 0.0.4, d'après le dernier échantillon), désactivé par défaut (404). Avec
  `QUAI_PROMETHEUS=true`, il exige le secret `QUAI_PROMETHEUS_TOKEN` (32 caractères au moins) en `Authorization: Bearer`, comparé à temps
  constant : exception à la règle des permissions, motivée par l'absence de session du gateway chez un collecteur, déclarée dans la table
  des routes (`Garde::Jeton`).

### Logs des conteneurs

- **Collecte** (tâche toutes les 5 s) : chaque conteneur qui tourne d'un service (étiqueté Quai, ou conteneur d'origine Compose/Dokploy)
  est suivi par un flux Docker `logs` (`follow`, `timestamps`, stdout et stderr distingués ; trait `Moteur::suivre_journaux`, moteur en
  mémoire pour les tests) ; un flux s'arrête avec son conteneur, la tâche suivante le relance s'il repart. Lignes écrites par lots (une
  transaction par lot, 500 lignes au plus) dans `journaux_lignes` (service, conteneur, horodatage Docker à la nanoseconde, flux, niveau,
  texte), avec un curseur par conteneur (`journaux_curseurs` : dernier horodatage et nombre de lignes à cet instant). Au redémarrage de
  Quai, la lecture reprend à la seconde du curseur et saute les lignes déjà gardées : ni trou ni doublon. Un premier suivi remonte au plus
  à la durée de rétention. Codes ANSI retirés, ligne tronquée à 16 Kio.
- **Masquage** : avant stockage et à nouveau au rendu (lignes gardées avant la création d'un secret), chaque valeur secrète du coffre
  (4 caractères au moins, aussi sous sa forme échappée en JSON) devient `${CLÉ}` (`coffre::masquage::Masque`) ; valeurs relues au plus
  toutes les 30 s par la collecte et le direct, aussitôt après l'application d'un brouillon, à chaque appel de `GET /services/{name}/logs`.
  Une recherche d'une valeur secrète ne trouve donc rien.
- **Niveau** : ligne JSON (format `json` de `tracing_subscriber` : `level`, `fields.message`, autres champs ; ou `level`/`severity` et
  `message`/`msg`) ; sinon premier mot après au plus deux horodatages (`INFO`, `[WARN]`, `ERROR:`… : format texte par défaut de
  `tracing_subscriber`, celui des services Rust du dépôt), ou `level=…`. Rangs `trace` < `debug` < `info` < `warn` < `error` ; le filtre
  `level` est un minimum.
- **Recherche** : FTS5 (SQLite embarqué par sqlx, tokeniseur `trigram`, insensible à la casse) dès 3 caractères, sinon `LIKE` échappé ;
  index `(service, t)` pour les filtres et la pagination (`t` décroissant, curseur `t:id`).
- **Rétention** : par service, `QUAI_LOGS_LIGNES_MAX` lignes (50 000) et `QUAI_LOGS_JOURS` jours (7), réglables par service
  (`PUT /services/{name}/logs/retention`, `quai:admin`, journalisé `logs.retention`, purge aussitôt). Purge toutes les 5 min : lignes
  trop vieilles, au-delà du plafond (les plus anciennes d'abord), d'un service supprimé ; curseurs plus vieux que la plus longue rétention.
- **API** (`quai:read`) : `GET /services/{name}/logs` (filtres `since`, `until`, `q`, `level`, `container`, `limit`, `before`) rend
  `{service, lines: [{id, t, container, stream, level?, message, fields?, raw}], next, retention}` ; `GET /services/{name}/logs/stream`
  (SSE, modèle du suivi des déploiements) : historique (`tail`, ou après `Last-Event-ID`), puis évènements `line` en direct, depuis un canal
  `broadcast` alimenté par la collecte (un seul flux Docker par conteneur quel que soit le nombre de clients) ; 200 lignes par seconde au
  plus par client, le surplus compté dans un évènement `dropped` ; fermé avec la connexion du client.

### Sondes de disponibilité

- **Sondes** (table `sondes`) : URL https d'un nom de domaine public (ni IP, ni port autre que 443, ni identifiants), `GET` ou `HEAD`,
  codes attendus (`2xx,3xx` par défaut, ou `200`, `301`…), délai (10 s), intervalle (60 s, 30 au moins), mot-clé facultatif dans le corps
  (GET, 1 Mio lu au plus), échecs avant `down` (3). Gestion `quai:admin` (`POST /probes`, `PUT` et `DELETE /probes/{id}`, journalisés
  `probe.*`), lecture `quai:read`. Pas de création automatique à la création d'une route : `POST /probes/from-routes` crée une sonde
  `https://<domaine>/` pour chaque domaine du proxy qui n'en a pas (choix explicite, une route interne ou une API sans page d'accueil
  n'ayant pas forcément de sens à sonder).
- **Exécution** (tâche toutes les 5 s, 16 sondes en parallèle au plus) : client reqwest sans redirection suivie ni proxy, résolution DNS
  limitée aux adresses publiques (`commun::http::resolveur_public`) ; résultat (ok, code, durée, erreur) dans `sondes_resultats` (brut,
  48 h) et `sondes_heures` (agrégat horaire, 30 jours), purgés à chaque tour. Disponibilité sur 24 h, 7 j et 30 j d'après les agrégats ;
  `GET /probes` et `GET /probes/{id}` donnent aussi la durée du dernier contrôle (`last_duration_ms`).
- **Certificat** : échéance lue sur le certificat présenté à la poignée de main de chaque contrôle https (`TlsInfo` de reqwest, lue par
  `x509-parser`), exposée en jours restants.
- **Évènements** : `probe_down` après `failures_before_down` échecs de suite, `probe_up` au premier succès suivant, `certificate_expiring`
  sous `QUAI_CERT_ALERTE_JOURS` jours (14), une fois par certificat (réarmé quand le certificat renouvelé repasse au-dessus) ; inscrits dans
  `surveillance_evenements` (cible `probe:<id>`), diffusés sur `Surveillance::abonner()` et passés à l'`Alerteur` (genres de même nom) ;
  le [moteur d'alertes](#alertes) lit l'état et l'échéance des sondes en base (règles `probe_down` et `certificate`).

## Alertes

Moteur d'alertes (`src/alertes/`) : des règles en base produisent des alertes (en cours, puis résolues), notifiées par des canaux.

- **Entrées.** Les évènements ponctuels passent par `AppState::alerter` : l'`Alerteur` de journalisation (`alerte : …` dans les logs,
  `Memoire` dans les tests) et la file du moteur (`Alertes`, qui implémente aussi `Alerteur`). Les conditions durables sont relevées à chaque
  tour (`constats.rs`) : dernier échantillon de l'hôte (mémoire, disques de `QUAI_METRIQUES_DISQUES`), statut de chaque service voulu démarré
  (d'après le dernier tour de la surveillance), sondes (état `down`, jours restants du certificat), dernière vérification de mise à jour.
- **Tour** (toutes les `QUAI_ALERTES_SECONDES`, 15 s, et peu après chaque évènement ponctuel) : règles, alertes en cours et silences lus en
  base, puis évaluation pure (`evaluation.rs`, sans horloge : l'instant est un paramètre, ce qui rend l'anti-bruit testable), actions
  appliquées (`depot.rs`), notifications mises en attente, envoi du groupe dont la fenêtre est écoulée.
- **Règles** (table `alertes_regles`, canaux par `alertes_regles_canaux`) : `{name, kind, enabled, severity (info, warning, critical),
  threshold, for_s, service, notify_resolved, channels}`. Une par genre est créée par la migration, sans canal (alertes gardées, rien
  n'est envoyé tant qu'aucun canal n'est branché) :

| Genre | Nature | Condition | Défaut |
|---|---|---|---|
| `service_down` | durable | service voulu démarré, arrêté, sans conteneur ou en boucle de redémarrage (`restarting`) | 120 s, critique |
| `healthcheck_failed` | durable | healthcheck Docker `unhealthy` | 300 s |
| `disk` | durable | un disque suivi à `threshold` % ou plus | 90 %, 300 s, critique |
| `memory` | durable | mémoire de l'hôte à `threshold` % ou plus | 90 %, 300 s |
| `certificate` | durable | certificat d'une sonde à moins de `threshold` jours | 14 jours |
| `probe_down` | durable | sonde `down` (après ses `failures_before_down` échecs) | critique |
| `quai_update` | durable | release `quai-vX.Y.Z` plus récente que la version compilée | info |
| `backup_failed` | ponctuelle | exécution, vérification ou restauration de sauvegarde en échec | critique |
| `deploy_failed` | ponctuelle | déploiement en échec | |
| `container_restart` | ponctuelle | conteneur relancé par Docker ou tué faute de mémoire (OOM) | |

- **Anti-bruit.** *Délai* : une condition durable doit tenir `for_s` secondes de suite (attente en mémoire, rendue par `GET /alerts` dans
  `pending`, perdue au redémarrage de Quai). *Une alerte par règle et par sujet* (`service:<nom>`, `host:memory`, `host:disk:<point>`,
  `probe:<id>`, `backup:target/<id>`, `quai`…) : une nouvelle occurrence d'un évènement ponctuel incrémente `occurrences` de l'alerte en
  cours sans nouvelle notification ; l'alerte ponctuelle est close sans notification après une heure sans nouvelle occurrence, ou à
  l'accusé de réception. *Regroupement* : les notifications d'un tour attendent `QUAI_ALERTES_REGROUPEMENT_SECONDES` (60 s, 0 : aussitôt)
  à compter de la première, puis partent en un envoi par canal. *Retour à la normale* : notifié si `notify_resolved` (conditions durables).
  *Silences* (`alertes_silences`, par règle, par service, les deux, ou global ; 60 s à 30 jours) : une alerte déclenchée pendant un silence
  est enregistrée (`silenced`) sans notification, ni à son retour à la normale ; un retour à la normale pendant un silence n'est pas
  notifié. Une règle désactivée ou supprimée clôt ses alertes sans notification.
- **Historique** (table `alertes`) : 2000 alertes résolues et 90 jours au plus, silences terminés gardés 7 jours, purgés à chaque tour.
- **Canaux** (table `alertes_canaux`), plusieurs par règle. Les secrets (URL de webhook, URL Discord, jeton ntfy) sont scellés par le coffre
  (clé dérivée de la clé maîtresse, domaine `quai:alertes:canal`) ; aucune réponse ni entrée du journal ne les contient : les routes rendent
  leurs noms (`secrets`) et un repère (`target` : hôte de l'URL, `hôte/topic`, destinataires). Les URL doivent viser une adresse publique
  en https (résolution DNS filtrée par `commun::http::client_public`), sauf `QUAI_ALERTES_ADRESSES_PRIVEES=true`. Délai de 10 s par envoi,
  sans nouvel essai ; dernier succès et dernière erreur gardés sur le canal (cause sans URL).
  - `webhook` : `POST` JSON sur `secrets.url`, en-têtes `X-Quai-Event: alerts | test` et, avec `secrets.secret`,
    `X-Quai-Signature: sha256=<HMAC-SHA256 du corps, en hexadécimal>`. Corps (format version 1) :
    `{"source": "quai", "version": 1, "test": false, "sent_at": "<RFC 3339>", "title": "…", "text": "<une ligne par alerte>", "alerts":
    [Alert]}`, où `Alert` est la forme de `GET /alerts` : `{id, rule_id, rule_name, kind, severity, subject, service, message, value,
    threshold, status (firing ou resolved), started_at, resolved_at, last_seen_at, occurrences, silenced, acknowledged_at, acknowledged_by}`.
  - `discord` : webhook Discord (`https://discord.com/api/webhooks/…`), un embed par alerte (10 au plus, couleur selon la gravité, vert
    au retour à la normale), aucune mention.
  - `ntfy` : publication JSON sur `config.server` (`https://ntfy.sh` par défaut), `config.topic`, priorité 5 (critique), 4
    (avertissement) ou 3, `secrets.token` facultatif en `Authorization: Bearer`.
  - `email` : `config.to` (1 à 10 adresses) par le SMTP de la plateforme (`QUAI_SMTP_*`, client SMTP intégré : STARTTLS, TLS direct, ou
    sans chiffrement pour Mailpit en dev ; authentification PLAIN refusée sans TLS), texte brut en UTF-8.
  - `estompe_push` : notification push d'Estompe (Web Push et FCM, ses abonnements existants) aux comptes qui ont `config.permission`
    (`quai:read` par défaut, `quai:operate` ou `quai:admin`). Quai appelle `POST http://<IP>:<QUAI_ESTOMPE_PORT>/internal/quai/notify`
    avec `Authorization: Bearer <QUAI_ESTOMPE_TOKEN>` et `{"permission", "title" (200 caractères au plus), "body" (le texte, 3000 au
    plus), "tag" ("test", "alerte-<id>" ou "alertes-<min>-<max>" : une notification de même étiquette remplace la précédente)}`.
    L'IP est résolue à chaque envoi pour le service `QUAI_ESTOMPE_SERVICE` (`estompe-api`), comme le proxy joint ses amonts : cible
    du service (table `cibles`), sinon IP du seul conteneur en cours du service géré par Quai, sinon de son conteneur d'origine Compose ;
    pour un service que Quai ne connaît pas encore (cohabitation avec Dokploy), conteneur Compose en cours dont le service
    (`com.docker.compose.service`) porte ce nom ; sinon échec « Estompe injoignable ». `QUAI_ESTOMPE_URL`, s'il est posé, force
    l'adresse (dev : `http://127.0.0.1:8080`). La route n'est joignable que par le réseau interne : comme tout `/internal/*`, elle doit
    rester bloquée par le reverse proxy public ([docs/security](../security/security.md)), et Quai ne l'appelle jamais par l'adresse
    publique d'Estompe. Estompe demande à aegis lesquels de ses comptes abonnés ont la permission (`POST /v1/check/batch`), n'accepte
    qu'une permission de l'application `quai` et répond `{"accounts", "devices"}` ([docs/estompe/quai.md](../estompe/quai.md)). Aucun
    appareil atteint, ou une erreur d'Estompe (`HTTP 503 (aegis_unavailable)`…), est un échec du canal. Le genre n'est proposé
    (`available_kinds`) qu'avec `QUAI_ESTOMPE_TOKEN` et `QUAI_ESTOMPE_SERVICE` (ou `QUAI_ESTOMPE_URL`) : `alertes::estompe::brancher`
    enregistre alors son `Expediteur` (`Alertes::enregistrer`) au démarrage ; sinon un canal existant de ce genre échoue (« non
    disponible »). Tout canal implémente le trait `envoi::Expediteur` (`envoyer(state, canal ouvert, envoi)`).
- **Mise à jour de Quai** (`mise_a_jour.rs`) : au démarrage puis toutes les 6 h, `GET {QUAI_GITHUB_API_URL}/repos/{QUAI_MISE_A_JOUR_DEPOT}/releases`
  sans jeton ; la plus haute version `quai-vX.Y.Z` (ni brouillon, ni préversion) est comparée à la version compilée. Résultat en mémoire
  (`GET /alerts/update`, `POST /alerts/update/check`). `QUAI_MISE_A_JOUR=false` coupe la vérification.
- **API** : lecture `quai:read` (`GET /alerts`, `/alerts/rules`, `/alerts/silences`, `/alerts/update`) ; accusé de réception, silences
  et vérification de mise à jour `quai:operate` ; règles et canaux (dont leur lecture, qui donne les destinataires, et le test d'envoi)
  `quai:admin`. Détail dans [`openapi.yaml`](openapi.yaml).

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base ; les conteneurs éphémères des sauvegardes, `fr.plbls.quai.ephemere`, ne comptent pas), `legacy_running` (le conteneur d'origine Compose du service tourne : service encore servi par Dokploy, voulu arrêté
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
`service.recreate`, `service.takeover`, `service.handback`, `service.release_origin`, `service.init_dump`, `service.init_dump.delete`, `volume.create`, `volume.delete`, `volume.adopt`,
`volume.release`, `network.create`, `network.adopt`, `vault.draft.add`, `vault.draft.discard`, `vault.import`,
`vault.apply`, `vault.reveal`, `route.create`, `route.update`, `route.delete`, `dns.upsert`, `dns.delete`, `deployment.create`,
`deployment.rollback`, `deployment.cancel`, `service.image`, `registry.update`, `registry.delete`, `images.prune`, `import.compose`,
`backup.destination.update`, `backup.key.reveal`, `backup.target.create`, `backup.target.update`, `backup.target.delete`, `backup.run`,
`backup.refresh`, `backup.verify`, `backup.restore`, `alert.ack`, `alert.rule.create`, `alert.rule.update`, `alert.rule.delete`,
`alert.channel.create`, `alert.channel.update`, `alert.channel.delete`, `alert.channel.test`, `alert.silence.create`,
`alert.silence.delete`, `alert.update.check`, `update.start`), cible (`service:<nom>`, `volume:<nom>`, `network:<nom>`,
`vault:draft`, `vault:<portée>`, `vault:<portée>/<clé>`, `route:<id>`, `dns:<domaine>`, `registry:ghcr.io`, `images`, `compose:<projet>`, `backup:destination`,
`backup:key`, `backup:target/<id>`, `backup:snapshot/<id>`, `alert:<id>`, `alert-rule:<id>`, `alert-channel:<id>`, `alert-silence:<id>`,
`quai`), détails (clés et portées, actions DNS, jamais de
valeur ni de jeton), résultat et message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

## Section de l'app

Entrée « Quai » du rail de la messagerie, visible seulement avec `quai:read` (`GET /me` de Quai, `QUAI_PUBLIC_URL`) ; `#/quai` ramène à
l'accueil sinon. Les actions sont masquées sans leur permission (l'API refuse de toute façon) : démarrer, arrêter, redémarrer, déployer,
annuler, revenir en arrière, reprendre un service et le rendre à Dokploy, lancer un backup, vérifier un instantané et relire le dépôt
avec `quai:operate` ; brouillon, collage `.env`, application et lecture d'un secret, import Compose et suppression du conteneur Dokploy,
réglages des backups (destination, clé, cibles), restauration et mise à jour de Quai (page Mise à jour : versions disponibles,
notes, progression, historique) avec `quai:admin`. Arrêt, retour arrière, lecture d'un secret ou de la
clé de backup, abandon et application du brouillon, application de l'import, reprise, retour à Dokploy, suppression du conteneur Dokploy,
relecture du dépôt, suppression d'une cible, import d'une clé de backup et mise à jour de Quai demandent une confirmation ; une restauration, deux (choix,
puis nom de l'élément retapé).
Le domaine de `QUAI_PUBLIC_URL` (`quai-api.plbls.fr`) doit mener à `127.0.0.1:7420` (`plbls.fr-infra`, pas encore fait) ; le
front appelle Quai avec le cookie du gateway (web) ou en Bearer (apps), depuis une origine de `QUAI_ALLOWED_ORIGINS`.

- **Vue d'ensemble** (`#/quai`) : résumé (services en bonne santé, servis par Dokploy, écarts de la réconciliation), un bandeau par écart
  (un seul pour les services encore servis par Dokploy, écart `legacy_running`, qui n'est pas un point à traiter), une ligne des backups
  (`GET /backups` : dernier instantané, nombre et taille, ou dernière exécution en échec, ou destination à configurer ; absente si la
  route n'est pas lisible) qui mène à l'écran Backups, tableau des services (domaines des routes, badge « Dokploy » quand le conteneur
  d'origine tourne, état d'après les conteneurs et les écarts, tag, stratégie), filtre par nom, image ou domaine, lien vers l'import
  (`quai:admin`). Au-dessus, la surveillance de l'hôte ([Surveillance](#surveillance), relue toutes les 15 s tant que l'onglet est
  visible) : cartes CPU, mémoire (et swap), disque (jauge avec le seuil), charge et réseau, chacune avec sa valeur, une courbe de la
  dernière heure (survol ou flèches pour lire un point) et un liseré quand un seuil est dépassé ; évènements récents de toutes les cibles
  (OOM, redémarrage, seuil, sonde en panne, certificat), menant au service ou à la sonde ; encart Disponibilité (sondes en panne,
  disponibilité 24 h, certificats bientôt expirés) qui mène à l'écran Disponibilité. En tête, un bandeau quand des alertes sont en cours
  (nombre, critiques, lien vers l'écran Alertes) et un autre quand une mise à jour de Quai est disponible (lien vers la release).
- **Fiche d'un service** (`#/quai/service/<nom>`) : encart « Conteneur Dokploy » quand le service a un conteneur d'origine (nom, état,
  santé, image ; Reprendre, Rendre à Dokploy, Supprimer le conteneur Dokploy, désactivé tant qu'il tourne), onglets Déploiements
  (déploiement en cours ou choisi, suivi en direct par SSE : étapes, dont « Conteneur Dokploy » pour une reprise, trafic en bleu-vert,
  journal ; déployer un tag choisi dans la liste du registre ou saisi, historique où une reprise est libellée « Reprise », retour arrière),
  Logs, Métriques, Configuration (définition, réseaux adoptés marqués, conteneurs), Domaines, Volumes (volumes adoptés marqués), et un
  lien vers ses variables.
  - Logs : suivi en direct (`GET /services/{name}/logs/stream`, fermé en quittant l'onglet ou la fiche) avec pause (les lignes reçues
    attendent, comptées) et reprise, défilement collé en bas tant qu'on ne remonte pas, ou plage passée (15 min à 7 jours) avec « Plus
    anciens » par pages de 200 ; recherche texte, niveau minimal, conteneur (ceux de Quai et le conteneur Dokploy) ; niveau en couleur,
    champs JSON dépliables, perte de lignes signalée (`dropped`), reprise proposée si le flux est coupé. Ligne de rétention en dessous,
    réglable par service avec `quai:admin` (lignes, jours, ou retour au réglage global).
  - Métriques : santé (état, redémarrages, dernier OOM, dernier code de sortie, conteneurs Quai et Dokploy avec leur origine), plage
    1 h, 6 h, 24 h, 48 h, 7 j ou 30 j, courbes CPU, mémoire (limite en repère), réseau (reçu, envoyé) et E/S disque (lu, écrit), et la
    dernière mesure par conteneur quand il y en a plusieurs ; relue toutes les 15 s (1 h, 6 h) ou 60 s.
- **Import depuis Dokploy** (`#/quai/import`, `quai:admin`) : compose (collé ou lu d'un fichier local), projet (`plbls` par défaut),
  préfixe, `.env` collé, lecture de l'environnement des conteneurs ; aperçu (services et écarts par champ avec leur décision, routes,
  réseaux et volumes, variables groupées par portée proposée avec leur décision, avertissements par service), application après
  confirmation, puis résumé et lien vers le brouillon du coffre, où rien n'est écrit avant son application. Une saisie modifiée après
  l'aperçu doit être revue avant d'appliquer.
- **Variables et secrets** (`#/quai/coffre[/<portée>]`) : portées à gauche (point = changement en attente dans le brouillon), mode Lignes
  (chaque ligne quittée devient des opérations du brouillon ; un secret inchangé n'est ni lu ni réécrit ; l'œil lit la valeur appliquée
  par `reveal`, après confirmation), mode « Coller un .env » (aperçu, décisions pour les cas à trancher, ajout au brouillon), héritage
  (dans un service, « Hériter d'une clé commune » coche les clés de Communs dont il n'hérite pas encore ; dans Communs, chaque clé dit
  quels services la reçoivent et « Choisir les services » coche ses héritiers : opérations `inherit` et `uninherit` du brouillon),
  recherche dans tout le coffre, barre du brouillon (tout annuler, revoir et appliquer, avec ou sans redéploiement).
- **Registre** (`#/quai/registre`) : état de la connexion GitHub, jeton et organisation (admin), images GHCR et services associés,
  association d'une image à un service, nettoyage des images (aperçu puis confirmation).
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
- **Disponibilité** (`#/quai/sondes[/<id>]`) : sondes HTTP (URL, service, état, disponibilité 24 h, 7 j et 30 j, dernière latence,
  jours avant l'expiration du certificat) ; le détail d'une sonde montre ses disponibilités, son dernier contrôle, son certificat, une
  barre par heure sur 7 jours, la durée des contrôles sur 48 h et les derniers contrôles. Avec `quai:admin` : créer (`#/quai/sondes/nouvelle`),
  modifier, supprimer (confirmation) une sonde, et « Créer depuis les routes » (une sonde par domaine qui n'en a pas).
- **Alertes** (`#/quai/alertes`, [Alertes](#alertes)) : résumé (alertes en cours, critiques, conditions en attente du délai, silences
  actifs), bandeau « mise à jour de Quai disponible » (lien vers la release) ; alertes en cours triées par gravité (règle, sujet menant au
  service, à la sonde ou aux backups, message, valeur et seuil, occurrences, accusé), conditions vraies qui attendent leur délai, silences en
  cours (portée, fin, auteur, raison), règles (condition en clair : seuil, délai, service ; gravité, canaux, retour à la normale), ligne de
  la dernière vérification de mise à jour, historique des alertes résolues (« Voir plus » jusqu'à 500). Relu toutes les 30 s tant que
  l'onglet est visible. Avec `quai:operate` : accuser une alerte, la mettre en silence d'un choix de durée (1 h à 7 jours, pour sa règle et
  son service), « Mettre en silence » (global, une règle, un service ou les deux, durée, raison), lever un silence (confirmation),
  « Vérifier maintenant ». Avec `quai:admin` : créer, modifier, activer ou désactiver, supprimer (confirmation) une règle (condition, gravité,
  seuil et délai selon le genre, service pour les genres liés à un service, canaux cochés, retour à la normale) ; canaux (genres de
  `available_kinds` seulement, repère, secrets posés par leur nom, dernier envoi ou dernière erreur) : créer, modifier (secret laissé vide =
  gardé, case pour retirer le secret de signature d'un webhook ou le jeton ntfy ; jamais réaffichés), « Tester » (cause de l'échec
  affichée), supprimer (confirmation, nombre de règles concernées) ; avertissement pour un canal e-mail sans `QUAI_SMTP_HOST`. Logique
  (libellés, conditions en clair, formulaires, validation, corps des requêtes, silences, mise à jour) dans `alertes.ts`.
- **Journal** (`#/quai/journal`) : journal d'audit, filtrable par cible.
- **DNS** (`#/quai/dns[/<zone>]`) : fournisseur, IP du VPS et sa source (configurée, détectée ou inconnue), erreur du fournisseur ; sans
  `QUAI_CLOUDFLARE_API_TOKEN`, un lien vers les variables communes pour créer ce secret. Choix de la zone, tableau de ses enregistrements
  (type, nom, contenu, proxied ou DNS seul, TTL, badge « Quai » pour ceux qu'il gère, services liés), filtre texte et « gérés par Quai seulement ».

L'onglet Domaines de la fiche d'un service montre l'état DNS de chaque route (géré par Quai, proxied ou DNS seul, ou non géré) et sa
disponibilité sur 24 h, qui mène à la sonde du domaine (ou, avec `quai:admin`, à la création d'une sonde préremplie). Avec
`quai:admin` : ajouter un domaine (domaine, préfixe, port) avec création facultative de l'enregistrement DNS, après l'aperçu du plan et de
ses avertissements ; créer, mettre à jour ou retirer l'enregistrement DNS d'une route ; supprimer une route. Remplacer un enregistrement
non géré par Quai, retirer un enregistrement et supprimer une route demandent une confirmation.

## Exploitation

Binaires sur l'hôte (`/opt/quai/bin/quai` et `quai-proxy`, dossier de l'utilisateur `quai`), unité `quai.service` sous l'utilisateur système `quai`, membre du groupe `docker` : l'accès
au socket Docker vaut celui de root, d'où le durcissement de l'unité (système en lecture seule sauf `/var/lib/quai` et `/opt/quai`, aucune capacité,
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
| `QUAI_DUMPS_DIR` | `/var/lib/quai/dumps` | dumps d'initialisation PostgreSQL des services, sous `StateDirectory=quai` ; ailleurs, l'ajouter à `ReadWritePaths` |
| `QUAI_DUMP_MAX_MIB` | `10240` | taille maximale d'un dump d'initialisation, en Mio (1 à 1048576) |
| `AEGIS_TOKEN_QUAI` | vide | jeton de l'application `quai` chez aegis (secret) |
| `QUAI_PROXY_CONTROL_SOCKET` | `/run/quai-proxy/controle.sock` | socket de contrôle de `quai-proxy` (lue par les deux binaires) |
| `QUAI_PROXY_KEY_FILE` | `/etc/quai/proxy.key` | clé du proxy quand `CREDENTIALS_DIRECTORY` n'est pas posé (credential `proxy.key`, prioritaire) |
| `QUAI_PROXY_HTTP_ADDR`, `QUAI_PROXY_HTTPS_ADDR` | `0.0.0.0:80`, `0.0.0.0:443` | écoute du proxy sans socket systemd |
| `QUAI_ACME_DIRECTORY` | Let's Encrypt | annuaire ACME, `off` pour n'en demander aucun |
| `QUAI_ACME_EMAIL` | vide | contact du compte ACME |
| `QUAI_IMAGES_GARDEES` | `3` | images gardées par service au nettoyage (1 à 50) : digests des derniers déploiements réussis |
| `QUAI_GITHUB_API_URL` | `https://api.github.com` | API GitHub (registre GHCR, mise à jour de Quai) |
| `QUAI_DNS_SOCKET` | `/run/quai/dns.sock` | socket des défis DNS-01, ouverte par Quai, utilisée par `quai-proxy` (`off` : ni socket ni DNS-01) |
| `QUAI_PUBLIC_IPV4`, `QUAI_PUBLIC_IPV6` | vides | IP publiques du serveur pour le DNS ; vides = détection par Cloudflare |
| `QUAI_BACKUP_DIR` | `/var/lib/quai/sauvegardes` | dossier de transit des sauvegardes et des restaurations (dumps, archives, copie de l'état), monté dans les conteneurs éphémères |
| `QUAI_INSTALL_DIR` | `/opt/quai` | installation : binaires dans `bin/`, marqueurs de la mise à jour en essai ; mise à jour depuis l'interface désactivée si `bin/quai` manque |
| `QUAI_MINISIGN_PUBKEY_FILE` | `/etc/quai/minisign.pub` | clé publique minisign des releases, quand elle n'est pas compilée dans le binaire (`QUAI_MINISIGN_PUB` au build) |
| `QUAI_BACKUP_VERIFY_SCHEDULE` | `0 5 * * 0` | vérification complète planifiée du dernier instantané de chaque cible (cron à 5 champs, heure locale) |
| `QUAI_METRIQUES_SECONDES` | `10` | intervalle d'échantillonnage de l'hôte et des conteneurs (5 au moins) |
| `QUAI_METRIQUES_DISQUES` | `/,/var/lib/docker,/var/lib/quai` | points de montage suivis, chemins absolus séparés par des virgules |
| `QUAI_SEUIL_CPU`, `QUAI_SEUIL_MEMOIRE`, `QUAI_SEUIL_DISQUE` | `90` | seuils de l'hôte en pour cent (évènements `threshold` et `recovered`) |
| `QUAI_PROMETHEUS` | `false` | `true` ouvre `GET /metrics` (format Prometheus) |
| `QUAI_PROMETHEUS_TOKEN` | vide | jeton du collecteur Prometheus, 32 caractères au moins, exigé avec `QUAI_PROMETHEUS=true` (secret) |
| `QUAI_LOGS_LIGNES_MAX` | `50000` | lignes de logs gardées par service (1000 à 1 000 000), réglable par service |
| `QUAI_LOGS_JOURS` | `7` | durée de garde des logs en jours (1 à 90), réglable par service |
| `QUAI_CERT_ALERTE_JOURS` | `14` | seuil de l'évènement `certificate_expiring` des sondes, en jours (1 à 90) |
| `QUAI_ALERTES_SECONDES` | `15` | intervalle du tour du moteur d'alertes (5 à 3600) |
| `QUAI_ALERTES_REGROUPEMENT_SECONDES` | `60` | fenêtre de regroupement des notifications (0 à 3600, 0 : envoi aussitôt) |
| `QUAI_ALERTES_ADRESSES_PRIVEES` | `false` | `true` accepte des URL de webhook et de ntfy vers des adresses privées, en http |
| `QUAI_MISE_A_JOUR` | `true` | vérification périodique de la dernière release de Quai et mise à jour depuis l'interface (`false` : coupées) |
| `QUAI_MISE_A_JOUR_DEPOT` | `Plblsfr/plbls.fr` | dépôt GitHub des releases `quai-vX.Y.Z` |
| `QUAI_SMTP_HOST` | vide | serveur SMTP de la plateforme pour les canaux `email` ; vide = pas d'e-mail |
| `QUAI_SMTP_PORT` | selon `QUAI_SMTP_TLS` | 587 (`starttls`), 465 (`tls`), 25 (`none`) |
| `QUAI_SMTP_TLS` | `starttls` | `starttls`, `tls` (TLS dès la connexion) ou `none` (dev, sans authentification) |
| `QUAI_SMTP_FROM` | vide | adresse d'expéditeur, requise avec `QUAI_SMTP_HOST` |
| `QUAI_SMTP_USER`, `QUAI_SMTP_PASSWORD` | vides | authentification SMTP, ensemble (mot de passe : secret) |
| `QUAI_ESTOMPE_SERVICE`, `QUAI_ESTOMPE_PORT` | vide, `8080` | service de l'API d'Estompe et son port, joint par l'IP Docker de sa cible ou de son conteneur : canal `estompe_push` |
| `QUAI_ESTOMPE_URL` | vide | adresse forcée de l'API d'Estompe, prioritaire (dev : `http://127.0.0.1:8080`) ; jamais l'adresse publique, où `/internal/*` est bloqué |
| `QUAI_ESTOMPE_TOKEN` | vide | jeton de service attendu par `POST /internal/quai/notify` d'Estompe (secret, lu aussi par `estompe-api`) ; requis avec les deux précédentes |
| `QUAI_ESTOMPE_PUBLIC_URL` | vide | front d'Estompe, lien de la [console locale](#console-locale) fermée (`GET /console/status`) ; doit figurer dans `QUAI_ALLOWED_ORIGINS` |
| `QUAI_CONSOLE_TOKEN_FILE` | `/etc/quai/console.hash` | empreinte du jeton de la [console locale](#console-locale) (`off` : console toujours fermée) ; l'ouverture forcée est écrite à côté (`.ouverture`) |

Installation, mise à jour et retour arrière depuis une release signée (`quai-vX.Y.Z`, binaires musl et unités, minisign) :
[installation](installation.md). Mise à jour depuis l'interface (page Mise à jour d'Estompe, `quai:admin`) : Quai vérifie la signature,
copie son état, se remplace et redémarre ; si la nouvelle version ne démarre pas, l'unité remet l'ancienne
([détail](installation.md#depuis-linterface)). Les migrations restent additives pour que ce retour reste possible. Clé maîtresse et clé du proxy (`quai cle generer`, refuse d'écraser une clé existante) dans `/etc/quai`,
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
| `etat.rs` | état partagé (configuration, base, moteur, verrous par service, dernier rapport de réconciliation, sauvegardes, surveillance, alertes), `alerter`, tâches périodiques |
| `base.rs` | ouverture de la base SQLite et migrations |
| `moteur/` | trait `Moteur` (conteneurs, environnement d'un conteneur inspecté, jamais rendu en JSON, images, tirage authentifié et digest épinglé, suppression d'une image, volumes, réseaux, journaux d'un conteneur et leur suivi en direct (stdout et stderr distingués, horodatages Docker), conteneur éphémère exécuté jusqu'à sa fin, pause et reprise, statistiques d'un conteneur sans flux) ; `docker.rs` par `bollard`, `memoire.rs` pour les tests (gestionnaire des conteneurs éphémères injectable) |
| `services/` | modèle et validation (`mod.rs`, empreinte, interpolation, `SpecConteneur` d'un service), stockage (`depot.rs`), actions (`actions.rs`), ordre et attente des `depends_on` (`dependances.rs`), fichiers de configuration (`fichiers.rs`), conteneurs d'origine Compose, handback et release-origin (`origine.rs`), routes (`http.rs`) |
| `reconciliation.rs` | comparaison base / Docker (`comparer`), tâche périodique, `GET /reconciliation` |
| `ressources.rs` | conteneurs, images, volumes, réseaux |
| `adoption.rs` | volumes et réseaux adoptés (table `ressources_adoptees`), adoption et libération |
| `journal.rs` | journal d'audit (`noter`, `GET /audit`) |
| `coffre/` | clé maîtresse et `quai cle generer` (`cle.rs`), chiffrement (`chiffrement.rs`), modèle et injection effective (`modele.rs`), opérations du brouillon et écarts (`operations.rs`), stockage (`depot.rs`), parseur `.env` et aperçu (`import.rs`), variables et fichiers d'un conteneur (`injection.rs`), masquage de la commande d'un conteneur inspecté et des logs (`masquage.rs`), redéploiement après application (`redeploiement.rs`), routes (`http.rs`) |
| `proxy/` | routes et cibles en base (`route.rs`), table de routage (`table.rs`), bascule atomique et drainage (`aiguilleur.rs`), relais HTTP et websockets (`passerelle.rs`), écoute et TLS (`serveur.rs`, `tls.rs`), ACME, `DefiDns` et choix du défi (`acme.rs`), client de la socket DNS-01 de Quai (`defi_dns.rs`), socket de contrôle, rechargement et client `Aiguillage` (`controle.rs`), `basculer` et `drainer` côté API (`cibles.rs`), routes HTTP (`http.rs`), configuration du binaire (`config.rs`) ; binaire `src/bin/quai-proxy.rs` |
| `dns/` | trait `FournisseurDns`, zone d'un domaine, jeton lu dans le coffre (`mod.rs`), client Cloudflare (`cloudflare.rs`), fournisseur en mémoire pour les tests (`memoire.rs`), table locale des enregistrements gérés (`depot.rs`), IP publique (`ip.rs`), plan et application (`service.rs`), socket DNS-01 (`defi.rs`), routes (`http.rs`) |
| `deploiement/` | modèle, registre des déploiements en cours (annulation, diffusion) et lancement (`mod.rs`), stockage (`depot.rs`), bleu-vert, recréation et reprise d'un service Compose (`execution.rs`), healthchecks et sondes HTTP/TCP (`sante.rs`), `Redeployeur` du coffre selon la stratégie (`redeploiement.rs`), routes et SSE (`http.rs`) |
| `registre/` | connexion GHCR, image d'un paquet, identifiants de tirage (`mod.rs`), jeton chiffré en base (`depot.rs`), client de l'API GitHub (`github.rs`), plan de nettoyage (calcul pur) et exécution (`nettoyage.rs`), routes (`http.rs`) |
| `import/` | import d'une stack Compose : lecture du YAML et conversion en définitions (`compose.rs`), interpolation de Compose (`interpolation.rs`), règles et labels Traefik (`traefik.rs`), catalogue embarqué et attribution des variables (`variables.rs`), aperçu et application (`http.rs`) |
| `sauvegarde/` | client S3 SigV4 et stockage en mémoire (`stockage.rs`), dépôt chiffré : blocs, manifestes, vérification, ramasse-miettes (`depot.rs`), rétention (`retention.rs`), cron (`planification.rs`), destination scellée et ouverture du dépôt (`destination.rs`), cibles (`cibles.rs`), copies par conteneurs éphémères et `VACUUM INTO` (`sources.rs`), exécutions, vérification et tâche planifiée (`execution.rs`), index local (`index.rs`), restauration (`restauration.rs`), verrou global et activité (`mod.rs`), routes (`http.rs`) |
| `metriques/` | lecture de l'hôte, trait `LecteurHote`, `/proc` et `statvfs`, lecteur simulé (`hote.rs`), calculs purs : CPU, débits, mémoire hors cache (`calcul.rs`), séries minute et heure, plages, évènements, purge (`depot.rs`), seuils et évènements de surveillance (`evenements.rs`), santé d'un service et détection des redémarrages et OOM (`sante.rs`), échantillonnage, dernier échantillon, canal des évènements et tâche, publication des évènements (`mod.rs`), routes (`http.rs`), exposition Prometheus (`prometheus.rs`) |
| `journaux/` | logs des conteneurs : niveau, JSON tracing, codes ANSI (`analyse.rs`), lignes, curseurs, recherche FTS5, rétention et purge (`depot.rs`), collecte par conteneur, canal du direct, masque du coffre, rendu (`mod.rs`), routes et SSE (`http.rs`) |
| `sondes/` | sondes de disponibilité : définition et validation, contrôle HTTP, échéance du certificat, transitions et évènements, tâche (`mod.rs`), stockage, agrégats et disponibilité (`depot.rs`), routes (`http.rs`) |
| `alertes/` | trait `Alerteur` et ses implémentations (logs, mémoire, moteur), file des évènements, attentes, regroupement, registre des `Expediteur`, tour et tâche (`mod.rs`), modèle et validation des règles, canaux et silences (`modele.rs`), conditions relevées et traduction des évènements (`constats.rs`), évaluation pure (`evaluation.rs`), stockage, secrets scellés, application des actions, purge (`depot.rs`), trait `Expediteur`, webhook, Discord, ntfy, e-mail (`envoi.rs`), push Estompe et sa configuration (`estompe.rs`), client SMTP (`smtp.rs`), mise à jour de Quai (`mise_a_jour.rs`), routes (`http.rs`) |
| `console/` | jeton et vérification (`mod.rs`), fichiers embarqués par `build.rs` (build de `web/quai-console`) et page de remplacement (`fichiers.rs`, `remplacement.html`), ouverture automatique, sondes et horloge injectables, ouverture forcée, `GET /console/status` et tâche (`ouverture.rs`) |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
