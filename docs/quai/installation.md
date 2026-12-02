# Installation de Quai

Installation sur le VPS à partir d'une release signée, copies de secours des clés, reprise sur un nouveau VPS depuis les sauvegardes,
mise à jour, retour à la version précédente, désinstallation, et publication d'une version côté mainteneur. Fonctionnement de Quai : [README](README.md) ; passage depuis Dokploy, Portainer et Traefik : [migration](migration.md).

**Jamais vérifié en vrai.** L'environnement de dev cloud n'a ni Docker ni systemd : les unités (activation par socket, `LoadCredential`,
durcissement), les commandes de ce document et la chaîne de livraison (binaires musl, signature) n'ont pas encore tourné sur un VPS.
Les tests de `api/quai` couvrent le code (Docker simulé, plus un cycle sur un vrai Docker en CI), pas l'installation. La première
installation sert de recette : corriger ce document à chaque écart.

## Release

Tag `quai-vX.Y.Z` (version `X.Y.Z` de `api/quai/Cargo.toml`), release GitHub du même nom :

| Fichier | Contenu |
|---|---|
| `quai-X.Y.Z-x86_64-unknown-linux-musl.tar.gz`, `quai-X.Y.Z-aarch64-unknown-linux-musl.tar.gz` | dossier `quai-X.Y.Z-<target>/` : binaires statiques `quai` et `quai-proxy`, unités systemd de [`deploy/quai`](../../deploy/quai/quai.service) (`quai.service`, `quai.socket`, `quai-proxy.service`, `quai-proxy.socket`) |
| `SHA256SUMS` | empreintes SHA-256 des archives |
| `<fichier>.minisig` | signature minisign de chaque fichier, `SHA256SUMS` compris |

Clé publique : `deploy/quai/minisign.pub` dans le dépôt (committée par PR à la création de la paire, section
[Publier une version](#publier-une-version)). Elle est copiée une fois sur le VPS (`/etc/quai/minisign.pub`) depuis une copie du dépôt
relue, jamais téléchargée à côté de la release qu'elle doit vérifier.

## Prérequis

- Debian 12 ou Ubuntu 22.04 et suivantes (systemd 247 ou plus, pour `LoadCredential`, `ProtectProc=invisible`, `RuntimeDirectoryPreserve`), x86_64 ou aarch64.
- Docker Engine (paquets de Docker ou de la distribution), groupe `docker`, socket `/var/run/docker.sock`.
- `minisign` (`apt install minisign`), `curl`, `sqlite3` (copie de la base avant une mise à jour).
- aegis joignable de l'hôte : [`deploy/docker-compose.yml`](../../deploy/docker-compose.yml) le publie sur `127.0.0.1:7421` (boucle locale
  seulement), et `plbls.env` pose `QUAI_AEGIS_URL=http://127.0.0.1:7421`. Vérifier : `curl -fsS http://127.0.0.1:7421/health`.
  Tant qu'il ne répond pas, toutes les permissions de Quai sont refusées (503 `aegis_unavailable`).
- Le gateway joignable de l'hôte à `QUAI_GATEWAY_URL` (`https://security.plbls.fr`) : il vérifie chaque session.
- Pour le proxy : les ports 80 et 443 libres (Traefik arrêté, voir [migration](migration.md)).

## Installer

Toutes les commandes sur le VPS. Version et cible :

```sh
V=0.2.0                                 # version à installer
T="$(uname -m)-unknown-linux-musl"      # x86_64 ou aarch64
R="https://github.com/Plblsfr/plbls.fr/releases/download/quai-v$V"
```

**1. Clé publique** (première fois) : depuis une copie du dépôt, `scp deploy/quai/minisign.pub vps:` puis
`sudo install -D -m 0644 minisign.pub /etc/quai/minisign.pub`. Variante sans fichier : `minisign … -P <clé>`, la clé étant la seconde
ligne de `minisign.pub`.

**2. Télécharger et vérifier.**

```sh
mkdir -p ~/quai-$V && cd ~/quai-$V
for f in "quai-$V-$T.tar.gz" SHA256SUMS; do curl -fLO "$R/$f" && curl -fLO "$R/$f.minisig"; done
minisign -Vm SHA256SUMS -p /etc/quai/minisign.pub     # signature des empreintes ; affiche le commentaire signé
sha256sum -c --ignore-missing SHA256SUMS              # « quai-…tar.gz: OK », sinon s'arrêter
tar -xzf "quai-$V-$T.tar.gz"
```

`minisign -Vm "quai-$V-$T.tar.gz" -p /etc/quai/minisign.pub` vérifie aussi l'archive par sa propre signature. Une vérification qui
échoue : ne rien installer.

**3. Binaires**, un dossier par version, et un lien `courant` (changer de version = changer le lien, l'ancienne reste sur le disque) :

```sh
sudo install -d -m 0755 "/opt/quai/$V"
sudo install -m 0755 "quai-$V-$T/quai" "quai-$V-$T/quai-proxy" "/opt/quai/$V/"
sudo ln -sfn "/opt/quai/$V" /opt/quai/courant
sudo ln -sfn /opt/quai/courant/quai /usr/local/bin/quai
sudo ln -sfn /opt/quai/courant/quai-proxy /usr/local/bin/quai-proxy
```

Les unités lancent `/usr/local/bin/quai` et `/usr/local/bin/quai-proxy`.

**4. Utilisateurs système.** `quai` dans le groupe `docker` (l'accès au socket Docker vaut celui de root, d'où le durcissement de
l'unité) ; `quai-proxy` dans le groupe `quai` (base partagée, socket de contrôle), jamais dans `docker` :

```sh
sudo useradd --system --no-create-home --shell /usr/sbin/nologin --groups docker quai
sudo useradd --system --no-create-home --shell /usr/sbin/nologin --gid quai quai-proxy
```

**5. Clés.** Clé maîtresse du coffre et clé du proxy, 32 octets aléatoires, écrites en 0400 par `quai cle generer` (refuse d'écraser un
fichier existant). Les deux restent à root : systemd les confie aux services (`LoadCredential`).

```sh
sudo install -d -m 0755 /etc/quai
sudo quai cle generer /etc/quai/master.key
sudo quai cle generer /etc/quai/proxy.key && sudo chown quai-proxy /etc/quai/proxy.key
```

Puis la [copie de secours de la clé maîtresse](#copie-de-secours-de-la-clé-maîtresse), tout de suite. La clé du proxy n'en a pas besoin :
perdue, elle coûte seulement de nouveaux certificats (`proxy.key` régénérée, certificats redemandés). TPM : voir
[Coffre](README.md#coffre) (`LoadCredentialEncrypted`).

**6. Configuration.** Valeurs non secrètes : `plbls.env` du dépôt, à la version installée, en `/etc/quai/plbls.env` (lu par
`PLBLS_ENV`, section Quai). Secrets : `secret/quai` de Vault, résolus à la main dans `/etc/quai/quai.env` (root, 0600, lu par systemd,
`EnvironmentFile`), format de [`deploy/quai/.env.example`](../../deploy/quai/.env.example) :

```sh
curl -fL "https://raw.githubusercontent.com/Plblsfr/plbls.fr/quai-v$V/plbls.env" | sudo install -m 0644 /dev/stdin /etc/quai/plbls.env
sudo install -m 0600 /dev/null /etc/quai/quai.env
sudoedit /etc/quai/quai.env             # AEGIS_TOKEN_QUAI=<valeur de secret/quai>
```

Une variable de `quai.env` l'emporte sur `plbls.env`, pour `quai` seulement : `quai-proxy.service` ne lit pas `quai.env`, un réglage du
proxy (`QUAI_ACME_DIRECTORY` de staging pour un essai, `QUAI_ACME_EMAIL`) se change dans `/etc/quai/plbls.env` ou par un
`systemctl edit quai-proxy` (`Environment=`). Une modification locale de `plbls.env` est perdue à la copie suivante : la reporter dans le
dépôt par une PR.

**7. aegis.** Rien à déclarer : aegis accepte `AEGIS_TOKEN_QUAI` comme application `quai` (variable du même nom dans l'onglet Environment
de la stack, `secret/quai`), Quai lui envoie son manifeste au démarrage puis toutes les 10 minutes. Donner ensuite les trois permissions
(`quai:read`, `quai:operate`, `quai:admin`) aux comptes d'administration, dans l'administration d'aegis.

**8. Unités et premier démarrage de Quai.**

```sh
sudo install -m 0644 "quai-$V-$T"/quai.service "quai-$V-$T"/quai.socket \
  "quai-$V-$T"/quai-proxy.service "quai-$V-$T"/quai-proxy.socket /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now quai.socket quai.service
```

`quai.socket` tient `127.0.0.1:7420` ; Quai reprend la socket que systemd lui passe (`LISTEN_FDS`). Au premier démarrage, systemd crée
`/var/lib/quai` (0770, `StateDirectory`) et Quai la base `quai.db` (migrations appliquées). Quai refuse de démarrer sans clé maîtresse
lisible de 32 octets, ou si la base ou le socket Docker sont inaccessibles : la raison est dans le journal.

**Console locale**, tant qu'Estompe, le gateway et aegis ne tournent pas (VPS neuf) : créer un jeton, puis ouvrir la console
par un tunnel SSH ([console locale](README.md#console-locale)). Elle sert à importer la stack, remplir le coffre et démarrer les
services, y compris ceux dont Quai a besoin pour l'interface d'Estompe.

```sh
sudo quai console jeton /etc/quai/console.hash   # affiche le jeton qc_… une seule fois
ssh -L 7420:127.0.0.1:7420 vps                   # depuis le poste, puis http://127.0.0.1:7420/console
```

Une fois Estompe, le gateway et aegis en place, la console se ferme d'elle-même (et se rouvre s'ils tombent) ; `sudo quai console ouvrir`
l'ouvre quand même pour une heure, `sudo rm /etc/quai/console.hash` la ferme jusqu'au prochain jeton. Fermée, elle renvoie vers la
section Quai d'Estompe (`QUAI_ESTOMPE_PUBLIC_URL` de `plbls.env`, une des origines de `QUAI_ALLOWED_ORIGINS`). L'interface est embarquée
dans le binaire des releases : rien à installer à côté.

**9. Proxy**, seulement une fois Quai démarré (la base doit exister) et les ports 80 et 443 libérés : déclarer les routes, arrêter
Traefik, puis `sudo systemctl enable --now quai-proxy.socket quai-proxy.service` ; ordre et retour arrière dans [migration](migration.md).
Les unités tiennent 80 et 443 par la socket : le proxy n'a aucune capacité réseau.

**10. DNS** (facultatif) : jeton Cloudflare dans le coffre, voir [Jeton Cloudflare](#jeton-cloudflare).

## Vérifier

```sh
curl -fsS http://127.0.0.1:7420/healthz          # {"status":"ok","version":"X.Y.Z"}
systemctl status quai.socket quai.service quai-proxy.socket quai-proxy.service
journalctl -u quai -n 100 --no-pager             # « quai sur la socket systemd 127.0.0.1:7420 », « coffre chargé, … »
journalctl -u quai-proxy -n 100 --no-pager       # « … routes chargées », « … certificats chargés »
```

Puis avec une session d'administration (cookie `__Secure-plbls_sid` d'Estompe, ou `Authorization: Bearer`) : `GET /me` rend
`permissions: {read: true, operate: true, admin: true}` ; `false` partout ou 503 `aegis_unavailable` : aegis injoignable (`QUAI_AEGIS_URL`)
ou `AEGIS_TOKEN_QUAI` absent ou faux. `GET /reconciliation` rend les conteneurs de l'hôte comptés (`ignored_containers`) sans écart.
Proxy : `curl -sI http://<domaine d'une route>/` répond 308 vers HTTPS.

## Jeton Cloudflare

Pour que Quai pose les enregistrements DNS des routes ([DNS](README.md#dns)) :

1. Dans Cloudflare, « My Profile », « API Tokens », « Create Token », modèle « Edit zone DNS » : permission `Zone` · `DNS` · `Edit`,
   ressources limitées aux zones utiles (« Include » · « Specific zone » · `plbls.fr`, une ligne par zone), sans autre permission ;
   restreindre aussi par adresse IP du VPS si possible.
2. Dans l'app, section Quai, « Variables et secrets », portée `commun` : nouvelle entrée `QUAI_CLOUDFLARE_API_TOKEN`, **secrète** (une
   entrée en clair est refusée), valeur = le jeton, puis appliquer le brouillon. Aucun service n'a à l'hériter : Quai la lit lui-même.
3. `GET /dns` rend `configured: true` et les zones du compte ; `ip.source` dit d'où vient l'IP du serveur (`QUAI_PUBLIC_IPV4` et
   `QUAI_PUBLIC_IPV6` de `plbls.env`, sinon détection).

Rotation : remplacer la valeur dans le coffre, elle sert dès l'appel suivant ; révoquer l'ancien jeton chez Cloudflare. Le défi DNS-01
du proxy passe par la socket `/run/quai/dns.sock` de Quai : `quai.service` doit être à jour (`RuntimeDirectoryMode=0750`, pour que le
groupe `quai` traverse `/run/quai`).

## Copie de secours de la clé maîtresse

À faire à l'installation, hors du VPS : sans la clé, les secrets du coffre sont perdus (la base seule ne suffit pas).

1. Sur le VPS : `sudo base64 -w0 /etc/quai/master.key` ; copier la ligne dans le gestionnaire de mots de passe de l'équipe (entrée
   « Quai, clé maîtresse »), jamais dans un dépôt, un ticket ou une messagerie. Vérifier : `sudo sha256sum /etc/quai/master.key`, et noter
   l'empreinte à côté.
2. Restauration (nouveau VPS, ou après perte) : `echo '<ligne>' | base64 -d | sudo tee /etc/quai/master.key >/dev/null`,
   `sudo chmod 0400 /etc/quai/master.key`, comparer `sha256sum` à l'empreinte notée, puis restaurer `quai.db`.
3. La sauvegarde de `quai.db` et la clé ne sont jamais stockées au même endroit.

## Configurer les sauvegardes

Une fois Quai démarré, avec `quai:admin` : créer le bucket chez l'hébergeur (OVH Object Storage, un utilisateur S3 dédié limité à ce
bucket), puis `PUT /backups/destination` :

```json
{"endpoint": "https://s3.gra.io.cloud.ovh.net", "region": "gra", "bucket": "plbls-sauvegardes", "prefix": "quai",
 "access_key_id": "…", "secret_access_key": "…"}
```

Quai teste l'accès, crée le dépôt et une clé de backup (32 octets aléatoires). Puis la copie de secours de la clé de backup (ci-dessous),
tout de suite, et les cibles (`POST /backups/targets`) : une cible `etat`, une cible `postgres` (mot de passe : entrée du coffre, par
exemple `{"scope": "commun", "key": "POSTGRES_PASSWORD"}`) et une cible `volumes`, chacune avec sa planification et sa rétention
(détail dans le [README](README.md#sauvegardes)). Lancer une première exécution de chaque (`POST /backups/targets/{id}/run`) et vérifier
son résultat (`GET /backups/runs/{id}`). Le dossier de transit (`QUAI_BACKUP_DIR`, `/var/lib/quai/sauvegardes`) reçoit les copies avant
envoi : prévoir sur le disque la place de la plus grosse base ou du plus gros volume.

## Copie de secours de la clé de backup

À faire dès la première configuration de la destination, hors du VPS : sans elle, les sauvegardes sont illisibles, et une reprise après
la perte du VPS est impossible (la clé est dans `quai.db`, scellée sous la clé maîtresse, donc perdue avec le serveur).

1. `POST /backups/key/reveal {"confirm": true}` (`quai:admin`, inscrit au journal `backup.key.reveal`) rend `backup_key` (base64) et
   `key_fingerprint`. Copier les deux dans le gestionnaire de mots de passe de l'équipe, dans une entrée à part (« Quai, clé de
   backup »), jamais dans un dépôt, un ticket ou une messagerie.
2. Elle est distincte de la clé maîtresse et se garde séparément : l'une sans l'autre ne suffit pas à tout reprendre (la clé de backup
   ouvre les sauvegardes, la clé maîtresse les secrets contenus dans l'état sauvegardé). Les identifiants S3 se gardent aussi à part
   (ils sont dans `quai.db`).
3. `key_fingerprint` de `GET /backups/destination` permet de vérifier plus tard que la copie correspond à la clé en place.

## Reprise sur un nouveau VPS

Le VPS est perdu ; restent le bucket, la copie de la clé de backup, celle de la clé maîtresse et les identifiants S3.

1. Installer Quai (étapes 1 à 8 ci-dessus), en restaurant la clé maîtresse depuis sa copie
   ([copie de secours](#copie-de-secours-de-la-clé-maîtresse), étape 2) au lieu d'en générer une.
2. `PUT /backups/destination` avec la même destination et `"backup_key": "<copie base64>"` : `repository: existing`, et l'index des
   instantanés est relu depuis le dépôt (`snapshots`). Une autre clé est refusée (409 `backup_key_mismatch`) sans rien enregistrer.
3. État de Quai (services, coffre, routes) : restaurer l'élément `quai.db` du dernier instantané de la cible `etat` en copie, puis la
   [bascule](README.md#sauvegardes) à la main, Quai arrêté. La base restaurée contient la destination et la clé de backup : rien à
   reconfigurer ensuite.
4. Démarrer les services (Docker recrée les volumes nommés vides), puis restaurer chaque volume (`mode: original`) et chaque base
   PostgreSQL (`mode: original`, une fois `postgres-main` démarré) depuis leurs derniers instantanés.


## Mettre à jour

1. Attendre la fin des déploiements et des sauvegardes en cours (`activity` de `GET /backups`) : un déploiement, une exécution ou une
   restauration en cours quand Quai s'arrête est marqué en échec au redémarrage.
2. Télécharger et vérifier la nouvelle version (étape 2), l'installer dans `/opt/quai/<nouvelle>` (étape 3, sans toucher au lien `courant`).
3. Copier la base : `sudo install -d -m 0700 /var/backups/quai && sudo sqlite3 /var/lib/quai/quai.db ".backup '/var/backups/quai/quai-<ancienne>.db'"`
   (copie cohérente, Quai et le proxy en marche). Elle est nécessaire pour revenir en arrière si la nouvelle version ajoute une migration.
4. Comparer les unités (`diff -u /etc/systemd/system/quai.service "quai-$V-$T/quai.service"`, et les trois autres) ; si elles changent,
   les copier puis `sudo systemctl daemon-reload`. Une unité `.socket` modifiée ne prend effet qu'au redémarrage de la socket, qui ferme
   le port un instant (`systemctl restart quai.socket`, ou `quai-proxy.socket` : coupure du trafic public).
5. Basculer les deux binaires ensemble, puis redémarrer :

```sh
sudo ln -sfn "/opt/quai/$V" /opt/quai/courant
sudo systemctl restart quai
sudo systemctl restart quai-proxy
curl -fsS http://127.0.0.1:7420/healthz          # nouvelle version
```

- `quai` : la socket garde le port pendant le redémarrage, les requêtes attendent dans la file. Les conteneurs ne sont pas touchés
  (Docker les fait tourner) ; Quai réécrit les fichiers de secrets et reprend la réconciliation.
- `quai-proxy` : 80 et 443 restent tenus par systemd, les nouvelles connexions attendent le nouveau processus. À l'arrêt, l'ancien
  n'accepte plus rien et laisse 25 s aux connexions ouvertes, puis les coupe (websockets compris : les clients se reconnectent) ; pendant
  cette attente, les nouvelles connexions patientent. Redémarrer le proxy hors des heures chargées.
- Les deux binaires appliquent les migrations à l'ouverture de la base : ils doivent rester à la même version (une version antérieure
  refuse une base migrée par une plus récente).

## Revenir à la version précédente

L'ancienne version est toujours dans `/opt/quai/<ancienne>` :

```sh
sudo ln -sfn /opt/quai/<ancienne> /opt/quai/courant
sudo systemctl restart quai quai-proxy
```

Si la version abandonnée a ajouté une migration (`api/quai/migrations`), l'ancienne refuse de démarrer (`migrations : …` dans le
journal) : arrêter les deux services, remettre la copie de l'étape 3 (`sudo install -o quai -g quai -m 0660 /var/backups/quai/quai-<ancienne>.db /var/lib/quai/quai.db`,
après avoir supprimé `quai.db-wal` et `quai.db-shm`), puis les redémarrer. Ce qui a été écrit depuis la copie (services, coffre,
routes, historique) est perdu. Unités modifiées : remettre aussi celles de l'ancienne archive. Garder au moins la version précédente
sur le disque ; supprimer les plus anciennes (`sudo rm -r /opt/quai/<version>`).

## Désinstaller

```sh
sudo systemctl disable --now quai-proxy.service quai-proxy.socket quai.service quai.socket
sudo rm /etc/systemd/system/quai.service /etc/systemd/system/quai.socket \
  /etc/systemd/system/quai-proxy.service /etc/systemd/system/quai-proxy.socket
sudo systemctl daemon-reload
sudo rm /usr/local/bin/quai /usr/local/bin/quai-proxy && sudo rm -r /opt/quai
```

Les conteneurs, volumes et réseaux créés par Quai restent dans Docker (étiquette `fr.plbls.quai.gere=true` : `docker ps -a --filter label=fr.plbls.quai.gere=true`) ;
les arrêter ou les reprendre ailleurs avant. Le trafic public s'arrête avec le proxy : relancer Traefik avant (retour arrière de la
[migration](migration.md)). Restent ensuite, à supprimer seulement après avoir gardé ce qui doit l'être (base et clé maîtresse : les
secrets du coffre) : `/var/lib/quai`, `/etc/quai`, `/var/backups/quai`, puis `sudo userdel quai-proxy && sudo userdel quai`.

## Publier une version

Côté mainteneur ; le workflow est [`quai-livraison.yml`](../../.github/workflows/quai-livraison.yml).

1. **Version.** La PR de version automatique (`chore(version)`, ouverte par `livraison.yml` après les fusions dans `main`) monte
   `version` dans `api/quai/Cargo.toml` d'après les fusions de branches `feat/` et `fix/` qui touchent Quai. La fusionner.
2. **Tag**, sur le commit de `main` qui porte cette version : `git tag quai-vX.Y.Z <commit> && git push origin quai-vX.Y.Z`.
3. **Workflow.** Le tag lance `quai-livraison.yml` : il refuse un tag hors de `main` ou différent de la version de `Cargo.toml`, construit
   la console locale (`web/quai-console`), puis `quai` et `quai-proxy` en statique pour `x86_64-unknown-linux-musl` et
   `aarch64-unknown-linux-musl` en y embarquant la console (échec si le binaire ne la contient pas), fait les archives et
   `SHA256SUMS`, signe chaque fichier avec minisign (secrets `QUAI_MINISIGN_KEY` et `QUAI_MINISIGN_PASSWORD` de l'environnement GitHub
   `livraison`) et publie la release `quai-vX.Y.Z`.
4. **Installer** sur le VPS : [Mettre à jour](#mettre-à-jour).

**Paire minisign**, une seule fois (elle n'existe pas encore). Sur un poste de mainteneur, avec `minisign` et `gh` :

```sh
gh api -X PUT repos/Plblsfr/plbls.fr/environments/livraison          # si l'environnement n'existe pas
minisign -G -p deploy/quai/minisign.pub -s ~/quai-minisign.key       # demande le mot de passe de la clé secrète
gh secret set QUAI_MINISIGN_KEY --env livraison < ~/quai-minisign.key
gh secret set QUAI_MINISIGN_PASSWORD --env livraison                 # demande la valeur
```

La clé secrète (contenu du fichier) et son mot de passe vont dans le gestionnaire de mots de passe de l'équipe (entrée « Quai, clé
minisign »), jamais dans le dépôt ; le fichier local est ensuite supprimé. `deploy/quai/minisign.pub` est committé par une PR, puis
copié sur le VPS (`/etc/quai/minisign.pub`). Changer de paire : même procédure, nouvelle clé publique par PR et sur le VPS ; les releases
déjà publiées restent vérifiables par l'ancienne seulement.
