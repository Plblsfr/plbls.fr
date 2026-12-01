# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit). Coffre, proxy public, déploiement bleu-vert et section de l'app n'existent pas encore.

| Où | Quoi |
|---|---|
| `api/quai` | API Rust (axum), binaire `quai`, membre du workspace Cargo ; base SQLite locale |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/quai/quai.service`](../../deploy/quai/quai.service), [`quai.socket`](../../deploy/quai/quai.socket) | unités systemd de l'hôte |
| [`deploy/quai/.env.example`](../../deploy/quai/.env.example) | secrets ; valeurs non secrètes dans [`plbls.env`](../../plbls.env) (section Quai) |

## Permissions

Déclarées à aegis par manifeste (application `quai`, jeton `AEGIS_TOKEN_QUAI`, renvoyé toutes les 10 minutes), fermées par défaut et
indépendantes : aucune n'entraîne l'autre, un compte d'administration reçoit les trois.

| Permission | Ouvre |
|---|---|
| `quai:read` | services, conteneurs, images, volumes, réseaux, écarts de réconciliation, journal d'audit (puis métriques et journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service (puis déploiement et retour arrière) |
| `quai:admin` | déclarer, modifier, supprimer un service ; créer un volume ou un réseau, supprimer un volume (puis secrets, sauvegardes, mise à jour de Quai) |

Chaque route relève d'une permission ou d'une exception motivée (`GET /healthz`, `GET /me`) : la table des routes l'impose
(`api/quai/src/routes.rs`) et un test parcourt toutes les routes (401 sans session ou avec une session invalide, 403 sans la permission,
y compris pour un compte qui a les deux autres). `GET /me` rend `permissions: {read, operate, admin}`. aegis injoignable : 503
`aegis_unavailable` sur les routes soumises à une permission ; `GET /me` répond quand même, droits faux. Sans `AEGIS_TOKEN_QUAI`, tout est refusé.

Authentification : cookie de session du gateway (`__Secure-plbls_sid`) ou `Authorization: Bearer`, vérifié par `GET /auth/me` du gateway
(cache de 30 s, droits aussi gardés 30 s au plus). Requête modifiante avec cookie : `Origin` dans `QUAI_ALLOWED_ORIGINS`, sinon 403
`bad_origin` ; CORS avec identifiants pour ces seules origines.

## Services

Un service est une ligne de la table `services` : image et tag, commande, variables non secrètes (`env`), volumes (nommés, ou chemin
absolu de l'hôte, jamais `/` ni le socket Docker), réseaux, ports publiés (sur `127.0.0.1` par défaut), healthcheck, stratégie de
déploiement (`bleu-vert` ou `recreation`, `recreation` par défaut), politique de redémarrage de Docker (`unless-stopped` par défaut), délai
d'arrêt (SIGTERM puis SIGKILL, 10 s par défaut) et état voulu (`running` ou `stopped`, posé par les actions). Un champ inconnu est refusé.

- **Démarrer** : sans conteneur, Quai tire l'image absente, crée les réseaux et volumes nommés absents (étiquetés Quai), crée
  `quai-<service>` (alias `<service>` sur chaque réseau) puis le démarre ; sinon il démarre les conteneurs arrêtés du service.
- **Arrêter** : arrêt propre de chaque conteneur du service, avec son délai. **Redémarrer** : redémarrage, ou démarrage si rien ne tourne.
- **Modifier** remplace la définition sans toucher aux conteneurs : ils deviennent « pas à jour » (écart `outdated`) jusqu'au prochain déploiement.
- **Supprimer** est refusé tant qu'un conteneur du service tourne ; les conteneurs arrêtés sont retirés, les volumes gardés.

Une action à la fois par service (verrou par nom). Chaque conteneur créé porte `fr.plbls.quai.gere=true`, `fr.plbls.quai.service=<nom>` et
`fr.plbls.quai.empreinte=<empreinte de la définition>`, qui détecte un conteneur créé d'une autre version de la définition (la stratégie
n'y entre pas). Seuls ces conteneurs, et les volumes étiquetés Quai, sont modifiés ; les autres sont listés et comptés, jamais touchés.

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base). Les écarts sont rendus par la route et écrits dans les logs quand ils changent ; rien n'est corrigé automatiquement.

## Journal d'audit

Toute requête modifiante qui passe le contrôle des droits est inscrite dans la table `journal`, acceptée ou refusée : quand, qui (`sub`
et nom), action (`service.create`, `service.update`, `service.delete`, `service.start`, `service.stop`, `service.restart`,
`volume.create`, `volume.delete`, `network.create`), cible (`service:<nom>`, `volume:<nom>`, `network:<nom>`), détails, résultat et
message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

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
| `QUAI_ALLOWED_ORIGINS` | vide | origines des fronts (CORS, CSRF) |
| `QUAI_GATEWAY_URL` | `GATEWAY_URL` | gateway vu de l'hôte |
| `QUAI_AEGIS_URL` | `AEGIS_URL` | aegis vu de l'hôte : `http://aegis:8080` du réseau Docker n'y est pas résolu |
| `QUAI_RECONCILIATION_SECONDES` | `60` | intervalle de la réconciliation (5 au moins) |
| `AEGIS_TOKEN_QUAI` | vide | jeton de l'application `quai` chez aegis (secret) |

Installation : `cargo build --release -p quai`, binaire copié en `/usr/local/bin/quai` ; `useradd --system --no-create-home --groups docker quai` ;
`plbls.env` copié en `/etc/quai/plbls.env` (lu par `PLBLS_ENV`), secrets de `secret/quai` (Vault) dans `/etc/quai/quai.env` (root, 0600,
lu par systemd) ; unités copiées dans `/etc/systemd/system`, puis `systemctl enable --now quai.socket quai.service`.
aegis : rien à déclarer (il lit `AEGIS_TOKEN_QUAI` comme application `quai`), puis les trois permissions aux comptes d'administration.
aegis doit être joignable de l'hôte (`QUAI_AEGIS_URL`) : tant qu'il ne l'est pas, toutes les permissions sont refusées.

Dev : `just quai-dev-run` (127.0.0.1:8097, base `/tmp/quai-dev.db`, Docker local). Tests : `just test-quai` (Docker simulé) ;
`cargo test -p quai -- --include-ignored` ajoute un cycle démarrer, arrêter, redémarrer sur un vrai Docker (`QUAI_TEST_DOCKER`), lancé par la CI.

## Code

| Module | Rôle |
|---|---|
| `config.rs` | variables `QUAI_*` et communes |
| `routes.rs` | table des routes : chacune a une permission ou une exception motivée ; tests de couverture et de conformité à OpenAPI |
| `garde.rs`, `identite.rs`, `droits.rs` | gateway (`/auth/me`), aegis (manifeste, `/v1/effective`), CORS et CSRF |
| `etat.rs` | état partagé (configuration, base, moteur, verrous par service, dernier rapport de réconciliation), tâches périodiques |
| `base.rs` | ouverture de la base SQLite et migrations |
| `moteur/` | trait `Moteur` (conteneurs, images, volumes, réseaux) ; `docker.rs` par `bollard`, `memoire.rs` pour les tests |
| `services/` | modèle et validation (`mod.rs`, empreinte, `SpecConteneur` d'un service), stockage (`depot.rs`), actions (`actions.rs`), routes (`http.rs`) |
| `reconciliation.rs` | comparaison base / Docker (`comparer`), tâche périodique, `GET /reconciliation` |
| `ressources.rs` | conteneurs, images, volumes, réseaux |
| `journal.rs` | journal d'audit (`noter`, `GET /audit`) |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
