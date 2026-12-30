# Régie

Administration des médias de plbls.fr, à part d'Entracte : un seul endroit pour régler et suivre Radarr, Sonarr, Lidarr, Prowlarr,
qBittorrent, cross-seed et les autres outils de la suite, sans ouvrir leurs interfaces. Ce document décrit ce qui existe aujourd'hui : le socle du service, les outils, la santé, les téléchargements, les cross-seeds, les dépôts et la fiche technique.

| Où | Quoi |
|---|---|
| [`api/regie`](../../api/regie/README.md) | API Rust (axum), membre du workspace Cargo, sans base de données (l'état d'un dépôt est dans son dossier, les réglages des outils dans `REGIE_REGLAGES`) |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`deploy/regie/.env.example`](../../deploy/regie/.env.example) | secrets, service `regie-api` de [`deploy/regie/docker-compose.regie-api.yml`](../../deploy/regie/docker-compose.regie-api.yml) |
| [`web/taniere/src/sections/regie`](../../web/taniere/src/sections/regie) | page « Médias » de [Tanière](../taniere/README.md) |

## Accès

Une seule porte : [Tanière](../taniere/README.md), qui se présente avec `Authorization: Bearer <TANIERE_TOKEN>` et nomme l'administrateur
(`X-Taniere-Sub`, `X-Taniere-Nom`). Sans `TANIERE_TOKEN`, tout est refusé.
Chaque route le demande ou porte une exception motivée (santé) : la table des routes l'impose (`api/regie/src/routes.rs`) et un test les
parcourt toutes.

## Outils

La liste des outils se règle dans Tanière (`/admin/tools`) : adresse, clé, allumé ou éteint. Elle est enregistrée dans `outils.json`, sous `REGIE_REGLAGES`,
lisible de Régie seule : un volume propre, jamais partagé avec qBittorrent ou un autre service, car il contient les clés.

- **Au départ**, tant que ce fichier n'existe pas, la liste vient des variables `REGIE_*_URL` et `REGIE_*_CLE`. Dès le premier enregistrement elles ne sont
  plus lues, sauf les adresses, proposées quand on ajoute l'outil. Perdre le volume ramène à cet état.
- **Outils pilotés** : Prowlarr, Radarr, Sonarr, Lidarr, qBittorrent et cross-seed, un seul de chaque. Les autres (Bazarr, Jellyfin, Jellyseerr… et « Un autre outil »,
  avec le nom que l'on veut) sont seulement surveillés : Régie vérifie qu'ils répondent et lit leur version quand elle connaît leur API (`MODELES`, `outils.rs`).
- **Éteindre** un outil le retire de la santé, des titres et des recherches, et garde ses réglages. Régie n'installe, n'arrête et ne redémarre aucun conteneur.
- La clé n'est rendue que par `GET /admin/tools/{id}/secret`, quand on demande à la voir.

Entracte garde ses propres variables pour Radarr et Sonarr : les changer ici ne le touche pas.

## Santé

`GET /admin/status` interroge les outils allumés en parallèle et répond toujours : un outil incomplet ou injoignable est
annoncé comme tel, sans bloquer les autres.

- **Services** : joignable ou non, version, alertes de santé que le service remonte (`/health` de Radarr, Sonarr, Lidarr et Prowlarr ;
  les alertes `ok` sont omises). qBittorrent : version, débits de réception et d'envoi, état de la connexion.
- **Indexeurs** (Prowlarr) : activé ou non, protocole, confidentialité, en panne (présent dans `/indexerstatus`), dernier échec et
  suspension. `POST /admin/indexers/{id}/test` relance le test de Prowlarr sur l'indexeur tel qu'il est configuré et rend sa raison en cas d'échec.
- **Disques** : dossiers racine de Radarr, Sonarr et Lidarr, espace libre, accessibilité. `GET /admin/disks` rend à part la place prise et libre de chaque
  disque, et la part des films, des séries et de la musique ; ce qui reste (téléchargements, autres fichiers) se déduit.
- **Téléchargements bloqués** : éléments des files de Radarr, Sonarr et Lidarr en avertissement ou en erreur (import refusé,
  téléchargement échoué), avec les messages du service. `DELETE /admin/queue/{service}/{id}` retire l'élément du service et du
  client de téléchargement ; avec `?retry=true`, la release est mise en liste de blocage et le service en cherche une autre.

Régie n'expose que ces routes : pas de proxy vers les services, pas d'accès à leurs réglages internes. Hors de `/admin/tools`, aucune réponse ne contient d'URL ni de clé
d'un service ; une erreur de connexion est rendue sans l'adresse.

## Téléchargements

`GET /admin/downloads` rend les torrents de qBittorrent (`/api/v2/sync/maindata`), ses catégories, ses tags et ses débits.
Chaque torrent porte son temps de partage actif (`seeding_time`, tel que qBittorrent le compte) et les octets envoyés, affichés dans la liste et la fiche.

- **En direct** : avec `?since=<version>`, la réponse attend le prochain changement (20 s au plus) ; l'app enchaîne les appels, sans
  intervalle de son côté. Régie relit qBittorrent toutes les `REGIE_SUIVI_MS` (1,5 s) tant qu'un appel attend, et s'arrête sinon.
  Une seule relecture sert tous les écrans ouverts. qBittorrent injoignable : le dernier instantané reste servi, avec `error`.
- **Rattachement aux titres** : un torrent présent dans la file de Radarr, Sonarr ou Lidarr (même identifiant de téléchargement) porte
  son film, son épisode ou son album ; les files sont relues toutes les 10 s. Un torrent terminé n'y est plus : son titre vient alors des
  1000 dernières récupérations de l'historique de chaque service, relu toutes les 10 minutes, et la fiche d'un torrent (`GET /admin/downloads/{hash}`) cherche plus loin. Les autres gardent le nom du torrent.
- **Actions** : suspendre, reprendre (routes `stop`/`start` de qBittorrent 5, `pause`/`resume` de la version 4 en repli), revérifier,
  supprimer avec ou sans les fichiers, changer la catégorie (parmi celles de qBittorrent), ajouter ou retirer des tags, limiter le débit
  d'un torrent, limites globales et mode alternatif (`PUT /admin/transfer`), priorité des fichiers d'un torrent.
  Chaque corps est validé avant tout appel à qBittorrent (identifiants de torrent, bornes, catégorie connue).

Ne sont pas exposés : les préférences de qBittorrent (dont le programme lancé en fin de téléchargement), le changement d'emplacement
d'un torrent, la création de catégories, l'ajout d'un torrent par lien.

## Cross-seeds

Un même contenu partagé sur plusieurs trackers est, dans qBittorrent, autant de torrents. L'app les réunit en un titre (`grouper`, `regie.ts`) : même taille à l'octet
près, ou même nom une fois la ponctuation retirée. La liste vient donc de qBittorrent et reste visible sans cross-seed.

`POST /admin/cross-seeds/search` demande une recherche à [cross-seed](https://www.cross-seed.org) 6 : pour un titre (`/api/webhook`), même s'il a été cherché récemment,
ou pour tous (`/api/job`), dans les délais que cross-seed s'impose. cross-seed ne rend pas de résultat : un partage trouvé apparaît dans qBittorrent.

## Dépôts

Mettre en partage un contenu que l'on a soi-même publié : le tracker donne le `.torrent`, l'app l'envoie avec ses fichiers.

1. **Le `.torrent`** (`POST /admin/deposits`, 10 Mo au plus) est lu par Régie : nom, fichiers, tailles, empreinte v1, tracker (nom d'hôte
   seul). Sont refusés un torrent illisible ou sans empreintes v1, un nom ou un chemin dangereux (`..`, `/`, caractère de contrôle),
   deux fichiers de même chemin, plus de 5000 fichiers. L'identifiant du dépôt est tiré au hasard par Régie (32 chiffres hexadécimaux) et nomme son
   dossier ; redéposer le même `.torrent` (même empreinte) rend le dépôt existant. Le total des tailles annoncées ne dépasse pas `REGIE_DEPOTS_GO`.
2. **Les fichiers** arrivent par morceaux (`PUT /admin/deposits/{id}/files/{index}?offset=`, 32 Mo au plus, 16 Mo envoyés par l'app),
   écrits directement sous le nom que le torrent attend : `<REGIE_DEPOTS>/<id>/contenu/<chemin du torrent>`. Aucun chemin n'est construit depuis une valeur d'une requête : un dépôt
   demandé par son identifiant est cherché parmi les dossiers existants, et son `.torrent` est relu du disque. Un morceau n'est accepté
   qu'à la position déjà reçue, sinon 409 avec cette position : un envoi coupé reprend où il s'est arrêté, même après fermeture de la page.
   Avant chaque écriture, le dossier réel de la cible (liens symboliques résolus) doit être sous `REGIE_DEPOTS`, et la cible ne doit pas
   être un lien : un lien posé dans le dossier par un autre service ne fait rien écrire ailleurs.
   L'app associe les fichiers choisis à ceux du torrent par la taille, puis par le chemin : leur nom sur l'appareil n'a pas à être le bon.
3. **La vérification** (`POST /admin/deposits/{id}/seed`) : le torrent est ajouté à qBittorrent à l'arrêt, sur le dossier du dépôt
   (tag `regie`), et revérifié. À 100 %, il démarre (`seeding`). Sinon il reste à l'arrêt (`mismatch`) et chaque fichier porte sa part
   valide : on remplace les fichiers en cause (`reset=true`), puis on relance. Rien n'est jamais téléchargé pour compléter.
4. **L'import** : Radarr, Sonarr ou Lidarr analyse le dossier du dépôt (`/manualimport`) ; l'app montre ce qu'il reconnaît et pourquoi il
   écarte le reste, puis confirme (`ManualImport` en mode copie : un lien physique quand le service y est autorisé, le fichier reste en
   partage). Pour un film, on peut rattacher tout le dépôt à un film de Radarr choisi à la main. Le titre doit déjà exister dans le service.

`GET /admin/deposits/{id}?wait=<état>` attend le changement d'état (20 s au plus) : l'app suit la vérification sans intervalle.
L'état d'un dépôt (`depot.json`) et son `.torrent` (`source.torrent`) sont dans son dossier : il n'y a pas de base de données.
Supprimer un dépôt retire le torrent de qBittorrent et efface son dossier ; les fichiers importés par lien physique restent en bibliothèque.

## Fiche technique

Pour préparer une publication sur un tracker : `GET /admin/library/{service}?q=` cherche un film, une série ou un album dans Radarr,
Sonarr ou Lidarr, et `GET /admin/library/{service}/{id}/sheet` rend sa fiche : titre, année, durée, genres, identifiants (TMDB, IMDb,
TVDB, MusicBrainz), et pour chaque fichier son nom, sa taille, sa qualité, son groupe, sa vidéo (codec, définition, profondeur, plage
dynamique, cadence, débit), son audio (codec, canaux, langues, débit), ses sous-titres et sa durée. Tout vient de ce que le service a
déjà analysé : Régie ne lit aucun fichier de la bibliothèque et ne rend jamais de chemin, seulement des noms de fichiers.
L'app en fait un texte à copier (`sheetText`), limité à une saison pour une série.

Clients : `X-Api-Key` pour Radarr et Sonarr (`/api/v3`), Lidarr et Prowlarr (`/api/v1`). qBittorrent : clé d'API
`REGIE_QBITTORRENT_CLE` en `Authorization: Bearer` (qBittorrent 5.2 ou plus récent), sans connexion ni cookie. Sans clé, connexion par
`POST /api/v2/auth/login` avec le compte de l'interface web, cookie de session gardé en mémoire et renouvelé sur un 401 ou un 403.
Un refus (clé ou identifiants refusés, adresse bannie) n'est pas retenté aussitôt : Régie attend 30 s, puis le double à chaque nouveau
refus, 15 minutes au plus, et l'écran affiche la raison et le délai. qBittorrent bannit en effet une adresse après quelques échecs.

## Page « Médias » de Tanière

- **Outils** : ce qui est à traiter en tête, puis un outil par ligne (interrupteur, adresse, clé), les sites de recherche et la place prise par type sur chaque disque.
- **Téléchargements** : les copies d'un même contenu sur une seule ligne, filtres (état, type, tracker, objectif de partage), tri et actions sur plusieurs titres. Les filtres sont dans l'adresse de la page.
- **Cross-seeds** : les trackers où chaque titre fini est partagé, et la recherche d'un titre ou de tous. cross-seed ne rend aucun résultat : un nouveau partage se voit quand il arrive dans qBittorrent.

L'onglet Outils relit l'état à l'ouverture, au bouton « Actualiser » et après chaque action ; les téléchargements suivent qBittorrent en direct
tant qu'ils sont affichés (`Suivi`, `regie.svelte.ts`) ; les dépôts envoient les fichiers par morceaux (`envoyerFichier`) tant que la page
reste ouverte ; la fiche technique cherche un titre et affiche sa fiche à copier.

## Actions manuelles

- `plbls.fr-infra` : Radarr, Sonarr, Lidarr, Prowlarr et qBittorrent joignables depuis
  la stack (réseau `MEDIAS_NETWORK`), aux adresses de `plbls.env` (`REGIE_*_URL`) ou à celles réglées dans Tanière.
- Volume `regie-reglages`, monté sur `REGIE_REGLAGES` : sans lui, Régie démarre avec les variables mais refuse d'enregistrer un réglage.
- Clés, facultatives (elles se donnent dans Tanière) : `REGIE_RADARR_CLE`, `REGIE_SONARR_CLE`, `REGIE_LIDARR_CLE`, `REGIE_PROWLARR_CLE`,
  `REGIE_QBITTORRENT_CLE`.
- Dépôts : un dossier `REGIE_DEPOTS` sur le même système de fichiers que les bibliothèques, monté en écriture dans `regie-api` et visible
  de qBittorrent et de Radarr, Sonarr, Lidarr (`REGIE_DEPOTS_QBITTORRENT`, `REGIE_DEPOTS_ARR` s'ils le montent sous un autre chemin).
  `REGIE_GID` (variable de la stack) : groupe commun à ces services. Régie écrit sous ce groupe et ouvre ses fichiers au groupe (664, dossiers
  775) : sans cela, Linux refuse le lien physique d'un fichier que le service ne peut pas écrire, et l'import se rabat sur une copie.
- qBittorrent 5.2 ou plus récent : générer la clé dans Préférences > WebUI > API Key. Version plus ancienne : laisser la clé vide et
  donner `REGIE_QBITTORRENT_UTILISATEUR` et `REGIE_QBITTORRENT_MOT_DE_PASSE`.
- `TANIERE_TOKEN` (`secret/commun`) dans les variables de la stack.

## Version

Composant `regie` : version montée à chaque livraison (`regie` dans `.version`, recopiée dans le `Cargo.toml` d'`api/regie` par la PR de livraison, voir `docs/estompe/AGENTS.md`), tag `regie-vX.Y.Z` (image `ghcr.io/plblsfr/regie`).
La page « Médias » suit les versions de Tanière (`taniere-v*`).
