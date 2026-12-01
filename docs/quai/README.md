# Quai

Orchestrateur du VPS plbls.fr, appelé à remplacer Dokploy et Portainer : Docker Engine reste le moteur, piloté par son socket, et Quai
garde en base la définition de chaque service. Ce document décrit ce qui existe aujourd'hui : le socle (services en base, API Docker,
réconciliation, permissions, journal d'audit) et le coffre des variables et secrets. Proxy public, déploiement bleu-vert et section de
l'app n'existent pas encore.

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
| `quai:read` | services, conteneurs, images, volumes, réseaux, écarts de réconciliation, journal d'audit, métadonnées du coffre et valeurs non secrètes (puis métriques et journaux) |
| `quai:operate` | démarrer, arrêter, redémarrer un service (puis déploiement et retour arrière) |
| `quai:admin` | déclarer, modifier, supprimer un service ; créer un volume ou un réseau, supprimer un volume ; brouillon, import et écriture du coffre, lecture d'une valeur secrète (puis sauvegardes, mise à jour de Quai) |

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
ensuite recréé (trait `Redeployeur`, implémentation `ParRecreation` : arrêt, suppression, création avec les nouvelles valeurs ; un
service voulu arrêté perd seulement ses conteneurs arrêtés, recréés à son prochain démarrage). Renommer ou supprimer une clé commune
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

Copie de secours, hors du VPS, à faire à l'installation : sans la clé, les secrets du coffre sont perdus (la base seule ne suffit pas).

1. Sur le VPS : `sudo base64 -w0 /etc/quai/master.key` ; copier la ligne dans le gestionnaire de mots de passe de l'équipe (entrée
   « Quai, clé maîtresse »), jamais dans un dépôt, un ticket ou une messagerie. Vérifier : `sudo sha256sum /etc/quai/master.key`, et noter
   l'empreinte à côté.
2. Restauration (nouveau VPS, ou après perte) : `echo '<ligne>' | base64 -d | sudo tee /etc/quai/master.key >/dev/null`,
   `sudo chmod 0400 /etc/quai/master.key`, comparer `sha256sum` à l'empreinte notée, puis restaurer `quai.db`.
3. La sauvegarde de `quai.db` et la clé ne sont jamais stockées au même endroit.

## Réconciliation

Au démarrage puis toutes les `QUAI_RECONCILIATION_SECONDES` (60 s), et à chaque `GET /reconciliation`, Quai compare la base à Docker. Écarts :
`missing` (censé tourner, sans conteneur), `stopped` (censé tourner, arrêté), `unexpected_running` (censé être arrêté), `outdated`,
`unhealthy` (healthcheck en échec), `duplicate` (plusieurs conteneurs du service tournent), `orphan` (conteneur étiqueté Quai sans
service en base). Les écarts sont rendus par la route et écrits dans les logs quand ils changent ; rien n'est corrigé automatiquement.

## Journal d'audit

Toute requête modifiante qui passe le contrôle des droits est inscrite dans la table `journal`, acceptée ou refusée : quand, qui (`sub`
et nom), action (`service.create`, `service.update`, `service.delete`, `service.start`, `service.stop`, `service.restart`,
`service.recreate`, `volume.create`, `volume.delete`, `network.create`, `vault.draft.add`, `vault.draft.discard`, `vault.import`,
`vault.apply`, `vault.reveal`), cible (`service:<nom>`, `volume:<nom>`, `network:<nom>`, `vault:draft`, `vault:<portée>`,
`vault:<portée>/<clé>`), détails (clés et portées, jamais de valeur), résultat et message d'erreur. `GET /audit` le rend du plus récent au plus ancien, par pages (`limit`, `before`), filtrable par cible.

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
| `QUAI_MASTER_KEY_FILE` | `/etc/quai/master.key` | clé maîtresse du coffre quand `CREDENTIALS_DIRECTORY` n'est pas posé (credential systemd, prioritaire) |
| `QUAI_SECRETS_DIR` | `/run/quai/secrets` | fichiers des secrets injectés en fichier (tmpfs, `RuntimeDirectory=quai` gardé entre deux redémarrages de Quai) |
| `AEGIS_TOKEN_QUAI` | vide | jeton de l'application `quai` chez aegis (secret) |

Installation : `cargo build --release -p quai`, binaire copié en `/usr/local/bin/quai` ; `useradd --system --no-create-home --groups docker quai` ;
`sudo mkdir -p /etc/quai && sudo quai cle generer /etc/quai/master.key` (refuse d'écraser une clé existante), puis sa copie de secours (section Coffre) ;
`plbls.env` copié en `/etc/quai/plbls.env` (lu par `PLBLS_ENV`), secrets de `secret/quai` (Vault) dans `/etc/quai/quai.env` (root, 0600,
lu par systemd) ; unités copiées dans `/etc/systemd/system`, puis `systemctl enable --now quai.socket quai.service`.
aegis : rien à déclarer (il lit `AEGIS_TOKEN_QUAI` comme application `quai`), puis les trois permissions aux comptes d'administration.
aegis doit être joignable de l'hôte (`QUAI_AEGIS_URL`) : tant qu'il ne l'est pas, toutes les permissions sont refusées.

Dev : `just quai-dev-run` (127.0.0.1:8097, base `/tmp/quai-dev.db`, clé jetable `/tmp/quai-dev.key` créée au besoin, Docker local). Tests : `just test-quai` (Docker simulé) ;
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
| `coffre/` | clé maîtresse et `quai cle generer` (`cle.rs`), chiffrement (`chiffrement.rs`), modèle et injection effective (`modele.rs`), opérations du brouillon et écarts (`operations.rs`), stockage (`depot.rs`), parseur `.env` et aperçu (`import.rs`), variables et fichiers d'un conteneur (`injection.rs`), redéploiement après application (`redeploiement.rs`), routes (`http.rs`) |
| `interne.rs`, `http.rs` | santé, `GET /me` ; réponses JSON et erreurs `{error, message}` |
