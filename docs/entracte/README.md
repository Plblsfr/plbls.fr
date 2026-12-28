# Entracte

Films et séries, à part d'Estompe : une personne peut avoir accès à Entracte sans avoir accès à la messagerie. Entracte lit son
catalogue dans Radarr et Sonarr, décrit les titres avec TMDB, lit et transcode les fichiers lui-même (ffmpeg), garde la
progression et l'historique de chacun, reçoit les demandes de titres absents et prévient les demandeurs par notification push.
On regarde à plusieurs dans le salon cinéma d'Estompe, qui lit les titres d'Entracte.

| Où | Quoi |
|---|---|
| [`api/entracte`](../../api/entracte/README.md) | API Rust (axum, sqlx), membre du workspace Cargo |
| [`openapi.yaml`](openapi.yaml) | routes, vérifiées par un test (chaque route du code y figure, et rien d'autre) |
| [`transcodage.md`](transcodage.md) | lecture directe, HLS, paliers, accélération matérielle |
| [`telechargements.md`](telechargements.md) | téléchargement du fichier original : liens signés, enregistrement sur l'appareil |
| [`import-estompe.md`](import-estompe.md) | import unique des progressions et « déjà vus » de l'ancien bloc films d'Estompe (`entracte importer-estompe`), à lancer avant le déploiement du retrait de ce bloc |
| [`deploy/entracte/.env.example`](../../deploy/entracte/.env.example) | variables, service `entracte-api` de [`deploy/entracte/docker-compose.entracte-api.yml`](../../deploy/entracte/docker-compose.entracte-api.yml) |
| `web/estompe/src/sections/entracte/` | section Entracte de l'app (web, PWA, Windows, Android) |

## Permissions

Déclarées à aegis par manifeste (application `entracte`), toutes fermées par défaut :

| Permission | Ouvre |
|---|---|
| `entracte:access` | bibliothèque, lecture, reprise, historique, recherche, notifications |
| `entracte:request` | demander un titre absent, « Mes demandes » |
| `entracte:download` | télécharger le fichier original d'un titre (avec `entracte:access`, voir [telechargements.md](telechargements.md)) |
| `entracte:admin` | liste et traitement des demandes, pilotage de Radarr et Sonarr (recherche, releases, file, titres), fichiers écartés, état des synchronisations, détection des intros, activité du serveur |

Chaque route relève d'une permission ou d'une exception motivée (santé, `GET /me`, flux signés, webhooks, appel interne d'Estompe) :
la table des routes l'impose (`api/entracte/src/routes.rs`) et un test parcourt toutes les routes (401 sans session, 403 sans la permission).
`GET /me` répond sans permission Entracte : l'app y lit les sections à afficher.

## Catalogue

- Synchronisation périodique (`ENTRACTE_SYNC_MINUTES`, 15 par défaut), par les webhooks Radarr/Sonarr (`POST /webhooks/radarr`, jeton `ENTRACTE_WEBHOOK_TOKEN` en mot de passe
  du Basic auth (champs Username/Password du webhook, nom libre), en `Authorization: Bearer` ou, à éviter car journalisé, en `?token=…` ;
  type « Webhook », évènements import, renommage et suppression) et par le bouton d'administration. Une seule à la fois ; une demande reçue pendant une synchronisation en relance une à la fin.
- Seuls les fichiers connus de Radarr (films) et Sonarr (épisodes) entrent dans le catalogue ; un fichier présent sur le disque mais inconnu
  de Radarr/Sonarr est ignoré. Une série sans identifiant TMDB dans Sonarr n'est pas synchronisée : elle apparaît dans « fichiers écartés »,
  et ses fichiers déjà connus sont gardés.
- Un fichier qui contient plusieurs épisodes (`S01E01-E02.mkv`) sert chacun d'eux : `fichiers.titre_id` porte le premier, `fichiers_episodes` les suivants ;
  toute lecture passe par la vue `fichiers_titres`. Chaque épisode affiche la durée du fichier entier.
- Le chemin d'un fichier (traduit par `ENTRACTE_CHEMINS`) doit rester sous `ENTRACTE_MEDIAS` une fois les liens symboliques résolus,
  sinon il est ignoré et compté comme inaccessible.
- Chaque fichier passe le filtre (extensions autorisées, double extension, conteneur incohérent, absence de flux vidéo, nom suspect) puis
  ffprobe ; un fichier refusé va dans « fichiers écartés » avec sa raison (nom seul, jamais le chemin). Un fichier inchangé n'est pas réanalysé, sauf si
  son analyse date d'avant le relevé des sous-titres image : 50 fichiers au plus par synchronisation, sans toucher aux intros.
- Métadonnées et affiches TMDB gardées en base : un titre dont le fichier disparaît passe « absent » sans perdre son titre, son affiche ni
  son historique. Les images sont servies par Entracte depuis son cache, jamais par une URL tierce ;
  une image qui ne sert plus à aucun titre ni demande et n'a pas été lue depuis 30 jours est effacée (ménage toutes les heures).
- Radarr, Sonarr ou TMDB injoignable, ou dossier des médias inaccessible (aucun fichier lisible) : rien n'est retiré, la bibliothèque déjà synchronisée reste servie et l'erreur s'affiche dans
  l’en-tête d’Administration (état des services) (`GET /admin/status`). Une série que Sonarr ne sait pas lire n'arrête pas la synchronisation : les autres sont traitées,
  ses fichiers sont gardés et l'erreur la nomme ; après 2 minutes perdues en erreurs, les séries restantes attendent la synchronisation suivante.
- Identifiants publics propres à Entracte (UUID) : aucune réponse ne contient de chemin de fichier, d'identifiant Radarr/Sonarr ni d'URL TMDB.
  L'identifiant TMDB d'un titre, lui, est public (recherche et demandes). Seules les routes `/admin/arr/…`, réservées à l'administrateur,
  portent les identifiants et les dossiers racines de Radarr/Sonarr (voir « Pilotage de Radarr et Sonarr »).
- Genres : TMDB nomme autrement ceux des séries (« Science-Fiction & Fantastique », « Kids »). Entracte les range sous les noms des films
  (« Science-Fiction » et « Fantastique », « Enfants »), pour qu'un filtre trouve les deux.

Dans l'app, « Catalogue » montre les films et séries de TMDB, présents ou non (`GET /discover`), filtrés par type, genre et année, triés par
popularité, note (300 votes au moins) ou date de sortie ; « Disponibles » n'y laisse que les titres présents (`GET /library`). Sans genre
choisi, les journaux et débats télévisés sont écartés. Toucher une affiche ouvre un aperçu avec le résumé, sans quitter la liste : on y
regarde un titre présent, on y demande un titre absent. Entracte lit la liste des genres de TMDB une fois par démarrage.

Attribution : l'app affiche « Données et images fournies par TMDB » (conditions d'utilisation de l'API TMDB).

## Progression et historique

Position enregistrée par personne et par titre. Au-delà de 90 % de la durée, ou dès le début du générique de fin détecté s'il commence
plus tôt (et après la moitié du titre), le titre est vu : une entrée datée par titre, que revoir le titre met à jour ; les autres épisodes du même fichier sont vus avec lui. « Reprendre » liste les titres commencés et l'épisode suivant d'une série en cours. L'historique est lié au titre, pas au
fichier. Chacun ne lit et n'écrit que les siens (la personne est celle de la session, jamais un paramètre).

- **Marquer vu ou non vu** (`PUT /titles/{id}/seen`, `PUT /titles/{id}/seasons/{n}/seen`) : un film, un épisode, une saison ou une série
  (épisodes connus d'Entracte à ce moment). La marque est dans la table `marques`, à part de `vus` qui ne contient que les visionnages
  mesurés : elle ne donne ni badge, ni temps regardé, ni évènement Sablier, et un titre marqué à la main n'entre pas dans l'historique.
  « Non vu » remet la position à zéro et masque le titre de l'historique, sans toucher au temps regardé ni aux badges ; revoir le titre
  jusqu'au bout efface la marque, sans second `entracte.vu`.
- **Retirer de « Reprendre »** (`DELETE /titles/{id}/continue`) : retire le film ou toute la série, garde la position et l'historique ;
  une nouvelle lecture ou un nouvel épisode marqué vu l'y remet.
- **Retirer de l'historique** (`DELETE /history`) : le titre reste vu, badges et statistiques ne changent pas ; le revoir l'y remet.

Dans l'app, l'historique est une liste par jour (« Aujourd'hui », « Hier », puis la date) : les épisodes d'une même série vus le même
jour tiennent sur une ligne (`S1 · E5 à E8 · 4 épisodes`), qui ouvre la fiche de la série ; il se charge par pages de 100 titres.

## Badges

Un badge dit qu'un film, une saison ou une série a été **réellement regardé**, pas seulement marqué vu (`GET /badges`, rubrique
« Badges » de l'app). Code et tests : `api/entracte/src/badges.rs`.

- **Temps réel par titre** : chaque rapport de position ajoute à `progression.secondes_vues` le temps crédité comme pour Sablier (voir
  « Temps regardé » plus bas : avancer à la main ne compte pas), plafonné à la durée. Deux sauts comptent comme regardés, une fois
  chacun par personne et par titre : « Passer l'intro » (`POST /titles/{id}/intro-skipped`) crédite le reste de l'intro si la dernière
  position connue y est, ou au plus 20 s avant, et « Épisode suivant » (`POST /titles/{id}/outro-skipped`) crédite le reste du titre si
  la dernière position est à 180 s au plus de la fin, ou dans le générique de fin détecté (au plus 20 s avant son début), puis place
  la position à la fin (le titre devient vu).
- **Regardé** : un titre l'est dès que `secondes_vues` atteint 90 % de la durée, ou 90 % du temps avant le générique de fin détecté
  s'il commence après la moitié du titre (table `regardes`, une ligne par personne et par titre, jamais retirée). Le passage horaire
  des badges refait ce calcul pour toutes les progressions (générique détecté après coup). Revoir un passage compte : le cumul porte sur toutes les lectures du titre.
- **Badges** (table `badges`, jamais retirés) : un film regardé ; une saison (hors saison 0, les épisodes spéciaux) dont tous les épisodes
  sont regardés, le nombre attendu étant le plus grand de celui de TMDB (`saisons.episodes`) et des épisodes connus d'Entracte ; une
  série dont toutes les saisons ont leur badge. Daté du dernier titre regardé qui le complète. Une saison qui gagne des épisodes plus
  tard garde son badge.
- **Historique** : la migration `0004_badges` reprend tous les titres déjà vus (`vus`) comme regardés, à leur date. L'attribution
  tourne au démarrage puis toutes les heures (épisodes retirés, saisons renseignées après coup) et après chaque titre regardé.
- **Partage** : chaque nouveau badge part à Sablier (`entracte.badge`), qui le garde privé jusqu'à ce que la personne l'affiche sur son
  profil. Il n'y a pas de partage hors de l'app : dans Estompe, la personne envoie le lien de son badge (`#/films/badge/<clé>`) dans
  une conversation, où il devient une carte animée. Estompe lit le badge de l'auteur du message par
  `GET /internal/badges/{clé}?sub=` (jeton `ENTRACTE_SERVICE_TOKEN`), jamais celui du lecteur.
- **Animation** : cinq styles dessinés en canevas dans l'app (ticket de cinéma, Polaroïd, pellicule, générique de fin, amorce
  3-2-1), de 5 à 6,5 s, tirés du titre (un même film ou une même série a toujours le même), couleurs tirées de l'affiche. Elle se joue
  quand la carte devient visible, se rejoue d'un clic, et montre directement la dernière image si le système demande moins
  d'animations.

## Statistiques (Sablier)

Entracte émet des évènements vers [Sablier](../sablier/README.md) par la file commune (`commun::emission::Emetteur`, variables
`SABLIER_REDIS_URL`, `SABLIER_REDIS_PASSWORD`, `SABLIER_FILE_MAX`). L'émission ne bloque jamais une requête : sans `SABLIER_REDIS_URL`, ou
avec Redis arrêté, Entracte répond de la même façon et les évènements sont perdus. Les évènements ne portent que la personne et les
identifiants publics d'Entracte (titre, série), jamais de chemin de fichier ni d'identifiant Radarr, Sonarr ou TMDB.

| Évènement | Quand |
|---|---|
| `entracte.lecture` `{titre, genre, serie, secondes}` | à chaque rapport de position (`PUT /titles/{id}/progress`, toutes les 15 s en lecture, à la pause et à la fermeture) qui crédite au moins une seconde |
| `entracte.vu` `{titre, genre, serie}` | quand le titre devient vu pour la personne (première entrée dans son historique) : une seule fois par personne et par titre, même si la lecture continue, reprend ou si le titre est revu |
| `entracte.serie_terminee` `{serie}` | quand un épisode devient vu et que tous les épisodes connus de la série (présents ou absents) sont alors vus par la personne |
| `entracte.abandon` `{titre, genre}` | titre commencé, jamais vu, sans rapport de position depuis 30 jours ; daté de la fin de ces 30 jours |
| `entracte.intro_passee` `{titre}` | clic sur « Passer l'intro » (`POST /titles/{id}/intro-skipped`, titre dont l'intro est connue) |
| `entracte.badge` `{genre, titre, saison}` | badge obtenu (voir [Badges](#badges)) : `genre` `film`, `saison` ou `serie`, `titre` le film ou la série, `saison` le numéro ou `null` ; identifiant stable `badge:entracte:<sub>:<genre>:<titre>:<saison ou ->`, daté de l'obtention ; marqué `importe` quand il vient de l'attribution périodique |

- **Temps regardé** : mesuré par le serveur, jamais déclaré par le client. Entre deux rapports consécutifs d'une personne sur un titre,
  Entracte crédite le plus petit du temps d'horloge écoulé et de l'avancée de la position. Position inchangée (pause, mise en mémoire
  tampon) ou retour en arrière : rien pour cet intervalle, la lecture qui suit est comptée (revoir un passage compte). Saut en avant :
  seul le temps écoulé compte. Plus de 45 s entre deux rapports : rien. Le premier rapport d'une lecture ne crédite rien : la mesure
  perd au plus un intervalle de 15 s par lecture et par retour en arrière. Les fractions de seconde sont reportées sur le rapport suivant.
  Les repères sont en mémoire : un redémarrage d'Entracte perd au plus l'intervalle en cours de chaque lecture.
- **Abandon** : relevé toutes les heures (et au démarrage), seulement quand l'émission est active. La marque est gardée en base
  (`progression.abandon_le`) : un seul évènement par personne et par titre, même si la lecture reprend puis s'arrête de nouveau.
  Au premier démarrage avec l'émission active, les lectures déjà délaissées depuis plus de 30 jours sont relevées, à leur date.
- **Salon cinéma** : chaque participant envoie ses rapports de position comme en lecture seule ; son temps est donc compté ici une fois,
  comme toute lecture. Une intro passée y est comptée pour la personne qui a cliqué, pas pour les autres participants.

### Import de l'historique

`entracte importer-sablier` rejoue une fois l'historique d'Entracte (tables `progression` et `vus`) en évènements datés et marqués
`importe`, à lancer au moment où l'émission est mise en service :

| Historique | Évènements | Date |
|---|---|---|
| titre vu | `entracte.lecture` (`secondes` = durée du titre) et `entracte.vu` | date du « vu » |
| titre commencé, jamais vu | `entracte.lecture` (`secondes` = position atteinte) | dernier rapport de position |
| série dont tous les épisodes connus sont vus | `entracte.serie_terminee` | dernier épisode vu |
| badge (table `badges`, après une attribution) | `entracte.badge` | obtention |

Identifiants déterministes : `import:entracte:lecture:<sub>:<titre>`, `import:entracte:vu:<sub>:<titre>`,
`import:entracte:serie_terminee:<sub>:<série>`, et pour un badge le même identifiant qu'en direct. La commande peut être relancée : Sablier ignore un identifiant déjà reçu. Elle n'émet ni
abandon ni intro passée, attend l'accusé de Redis pour chaque évènement et s'arrête à la première erreur (`SABLIER_REDIS_URL` absent,
Redis injoignable) avec un code de sortie 1. Une lecture faite après la mise en service de l'émission est déjà comptée en direct :
relancer l'import plus tard ne la recompte pas si son titre était déjà dans l'import précédent, mais un titre commencé depuis y
entrerait une seconde fois.

```
docker exec <conteneur entracte-api> /app/entracte importer-sablier
```

En local (variables de `deploy/dev.env` chargées) : `cargo run -p entracte -- importer-sablier`. Code et tests : `api/entracte/src/sablier.rs`.

## Intros

Le lecteur propose « Passer l'intro » (bouton, ou touche S) tant que la position est dans `[debut, fin)` ; un clic saute à `fin`
et le signale à Entracte (`POST /titles/{id}/intro-skipped`, échec ignoré) pour les [statistiques](#statistiques-sablier) et les
[badges](#badges). « Épisode suivant » apparaît dès le début du générique de fin détecté (`outro` de la réponse de lecture), à défaut
dans les deux dernières minutes, et le signale de même (`POST /titles/{id}/outro-skipped`).
Dans « Regarder seul », l'épisode suivant se lance seul après un décompte de 10 s (« Lire maintenant », « Annuler » pour l'épisode en cours),
pendant le générique détecté ou, s'il est inconnu, à la vraie fin de l'épisode. La pause suspend le décompte ; il n'existe ni en erreur, ni
panneau des pistes ou choix de salon ouvert, ni pendant une diffusion. Il ne signale pas de générique passé : personne n'a appuyé. La case
« Enchaîner les épisodes » du panneau des pistes le coupe (retenu sur l'appareil).
Les bornes de l'intro et du générique viennent d'une comparaison audio entre les épisodes d'une même saison : les fichiers n'ont pas
besoin de chapitres. Seules les séries sont concernées (ni films, ni saisie manuelle). Dans le salon cinéma d'Estompe, le bouton
(ou la touche S) est proposé à qui peut piloter la lecture et déplace la séance de tous les participants à `fin`.

- **Mode** (Administration › Intros, gardé en base, `manuel` par défaut). `manuel` : rien ne démarre seul, l'administrateur lance
  « Analyser » série par série, puis « Réanalyser » ou « Effacer ». `automatique` : après chaque synchronisation du catalogue (et au
  moment où le mode est activé), les saisons jamais analysées sont mises en file.
- **Empreinte** : pour chaque épisode, les 10 premières minutes de la première piste audio (mono, 11 025 Hz, un seul fil, `nice`),
  passées à Chromaprint par le muxer `chromaprint` de ffmpeg, à défaut par `fpcalc` (les deux sont dans l'image). Une seconde
  empreinte couvre la fin : les 10 dernières minutes, jamais plus que la seconde moitié de l'épisode, placées grâce à la durée du
  fichier relevée par ffprobe (`fpcalc` la reçoit de ffmpeg par un tube). Les empreintes sont gardées en base (`empreintes`,
  `empreintes_fin`) et recalculées seulement si la taille ou la date du fichier change.
- **Comparaison** : les épisodes sont comparés deux à deux, à tous les décalages ; deux points se ressemblent s'ils diffèrent d'au
  plus `ENTRACTE_INTRO_BITS` bits (distance de Hamming) ; on garde la plus longue suite contiguë de 15 à 120 s, les trous d'au plus
  3 s étant tolérés. Une suite trop uniforme (silence) est ignorée. Les fins sont comparées de même, avec des génériques de 15 à
  600 s (un générique de 5 min ou plus est courant) ; un générique qui commencerait avant la fin de l'intro du même épisode est écarté.
- **Consensus** : pour un épisode, l'intro (comme le générique) est retenue si au moins 60 % de ses paires donnent les mêmes bornes (à 5 s près, médiane
  du groupe) ; un segment commun à deux épisodes seulement est rejeté dès que la saison en compte trois. Avec deux épisodes, leur
  unique paire suffit. Pour le générique, seul le début doit s'accorder : sa fin varie d'un épisode à l'autre (longueur de la
  distribution, scène après le générique) et ne sert pas au bouton.
- **Rattrapage** des épisodes sans majorité, dans cet ordre : un groupe d'au moins 3 paires et 20 % des paires (deux musiques dans la
  saison, ou un générique plus long dans une partie des épisodes ; le début le plus tôt du passage commun est alors retenu) ; puis la recherche
  des passages déjà retenus ailleurs dans la saison, avec 2 bits de tolérance en plus et dès 10 s (deux tiers de la durée minimale).
- **Générique estimé** : si au moins 3 épisodes et la moitié de la saison ont un générique, les épisodes restants reçoivent la plus
  courte distance à la fin relevée dans la saison (au plus tard, pour ne pas couper l'épisode). La colonne `estime` les distingue et
  l'administration affiche « estimé ». Une intro n'est jamais estimée : sa position change d'un épisode à l'autre.
- **File** : un seul travailleur, une saison à la fois ; une analyse interrompue par un redémarrage reprend. États d'une saison :
  jamais analysée, en file, en cours, trouvée (nombre d'intros et de génériques), rien trouvé, erreur (message sans chemin de
  fichier). Moins de deux épisodes ou aucun consensus, ni sur l'intro ni sur le générique, donne « rien trouvé » ; un échec de
  l'empreinte de fin ne met pas la saison en erreur, il la prive seulement de générique. Une saison « rien trouvé » ou « erreur » n'est pas réanalysée seule : elle le sera si un de
  ses fichiers change (épisode ajouté, retiré ou remplacé), ce qui la ramène à « jamais analysée », ou sur « Réanalyser ».
- **Administration › Intros** : une carte par série, une ligne par saison avec la part des épisodes dont l'intro et le générique
  sont connus (jauge verte si tous, orange sinon), « Analyser » pour une saison seule ou toute la série, et « Épisodes » qui détaille
  les bornes retenues pour chaque épisode (`GET /admin/intros/titles/{id}` : intro, début du générique et sa part de la durée).
- **Fichier remplacé** : ses bornes et son empreinte sont effacées à la synchronisation qui le constate ; les autres épisodes gardent
  les leurs jusqu'à la nouvelle analyse.
- **Réglages** : `ENTRACTE_INTRO_*` de [`plbls.env`](../../plbls.env) (durée analysée, durées minimale et maximale, bits, trou,
  consensus, tolérance, priorité `nice`, chemin de `fpcalc`), communs aux génériques sauf `ENTRACTE_GENERIQUE_ANALYSE_SECONDES`
  (durée analysée à la fin, 600) et `ENTRACTE_GENERIQUE_MAX_SECONDES` (durée maximale d'un générique, 600).
- **Saisons analysées avant les génériques** : les migrations `0006_generiques` et `0007_generiques_longs` (réglages ci-dessus) les ramènent à « jamais analysée » ; en mode automatique
  elles sont remises en file à la synchronisation suivante (les empreintes du début sont réutilisées), en mode manuel il faut
  « Analyser ». Leurs intros restent servies en attendant.
- **Valider sur le serveur** : `entracte analyser-intro <dossier d'une saison>` calcule les empreintes des vidéos du dossier, les
  compare et affiche les bornes des intros puis des génériques par épisode, sans base de données, écriture ni estimation. Dans le conteneur :
  `docker exec <conteneur entracte-api> /app/entracte analyser-intro "/srv/medias/<série>/<saison>"`.

## Demandes

- Recherche unique : titres présents et résultats TMDB absents, distingués, avec l'état d'une éventuelle demande.
  Les résultats TMDB dont le titre (ou le titre original) contient les mots cherchés passent devant, puis les plus populaires.
  TMDB ne tolère pas les fautes de frappe : quand aucun titre ne correspond (« dardevil »), Entracte demande à TVmaze
  (recherche floue de séries, sans clé, `ENTRACTE_TVMAZE_URL`, `https://api.tvmaze.com` par défaut) les noms proches, relance TMDB
  avec les deux premiers et met ces résultats devant (« Daredevil », série et film). TVmaze ne reçoit que le texte cherché ;
  injoignable, il est ignoré et la recherche reste celle de TMDB.
- Demande (`entracte:request`) : un film, une série entière ou des saisons précises (y compris une saison manquante d'une série présente).
  Une même demande en cours n'est pas dupliquée : la personne y est rattachée et sera prévenue comme le premier demandeur.
  Au plus 20 demandes en attente par personne, rattachements compris (409 `too_many_pending`) ; les administrateurs n'ont pas de limite.
- États : `en_attente`, `acceptee`, `refusee` (motif obligatoire), `disponible`.
- Accepter envoie le titre à Radarr (film surveillé, recherche lancée) ou à Sonarr (saisons demandées surveillées, recherche lancée).
  L'administrateur choisit l'emplacement (dossier racine), le profil de qualité et les tags parmi ceux de Radarr/Sonarr
  (`GET /admin/requests/options`). Les valeurs proposées sont celles que Radarr/Sonarr utilise déjà : la configuration d'Entracte
  (`ENTRACTE_RADARR_ROOT_FOLDER`, `ENTRACTE_RADARR_QUALITY_PROFILE`, idem `SONARR`) si elle y existe, sinon le dossier et le profil les plus
  utilisés par les titres de sa bibliothèque, les tags que porte plus de la moitié d'entre eux et, pour Radarr, la disponibilité minimale
  la plus utilisée (`released` à défaut) ; sans bibliothèque, les premiers déclarés. Un titre ajouté sans les tags habituels peut n'être
  cherché par aucun indexeur : dans Radarr/Sonarr, un indexeur qui porte des tags ne sert qu'aux titres qui en partagent un.
  Un titre déjà connu de Radarr/Sonarr garde ses réglages, sauf ceux que l'administrateur modifie : l'écran part de ses réglages actuels
  et n'envoie que les changements. Le profil et les tags sont toujours appliqués ; l'emplacement seulement si le titre n'a aucun fichier
  (`moveFiles=true`, le dossier éventuel suit). Avec des fichiers, il est gardé et l'écran le dit (`folder_kept`) : le changer
  déplacerait les fichiers, ou les ferait perdre de vue par Radarr/Sonarr.
  Un envoi en échec laisse la demande « acceptée » avec l'erreur, et « Renvoyer » rouvre le choix.
- « Disponible » : quand la synchronisation voit arriver le fichier (film), ou tous les épisodes annoncés par TMDB des saisons demandées.
  Une série demandée entière se ferme quand toutes les saisons dont TMDB annonce des épisodes sont complètes ; une saison annoncée plus
  tard sans épisode ne la bloque pas, une saison en cours de diffusion la garde ouverte jusqu'à son dernier épisode annoncé.

## Pilotage de Radarr et Sonarr

L'administration d'Entracte (`entracte:admin`, routes `/admin/arr/…`) fait le travail quotidien de Radarr et Sonarr ; leurs propres
interfaces ne servent plus qu'aux réglages (indexeurs, profils de qualité, clients de téléchargement, dossiers racines, listes d'import).

- **Suivi d'une demande** : une demande acceptée affiche l'avancement de ce que la file télécharge pour elle (même titre, et pour une
  demande de saisons, épisodes de ces saisons seulement), « bloqué » avec le motif, ou « sans téléchargement » quand le titre est
  surveillé, sans fichier et absent de la file. La file est relue toutes les 15 secondes tant que l'onglet est affiché.
- **Recherche automatique** (`POST /admin/arr/{service}/search`) : un film, une série, une saison, des épisodes ou tous les manquants ;
  le service choisit et récupère lui-même.
- **Recherche interactive** (`GET` puis `POST /admin/arr/{service}/releases`) : le service interroge tous ses indexeurs (de dix secondes
  à plus d'une minute, délai de 150 s côté Entracte et de 180 s dans l'app) et rend les releases avec qualité, langues, taille, sources,
  score et motifs de rejet ; l'administrateur en envoie une au client de téléchargement. Une release rejetée se force après
  confirmation. Le service ne garde une recherche qu'un temps : une release ancienne se récupère après une nouvelle recherche.
- **Téléchargements** : file complète des deux services, « Autre version » (retrait, liste noire et nouvelle recherche), « Retirer »
  (sans rien bloquer), import manuel d'un téléchargement bloqué (seuls les fichiers que le service liste pour ce téléchargement et
  rattache à un titre), historique des récupérations, liste noire.
- **Manquants** : titres surveillés, sortis, sans fichier (200 au plus par service, le total réel est affiché).
- **Catalogue et fiche** : tous les titres de Radarr et Sonarr ; par titre, surveillance, profil de qualité, nouvelles saisons,
  surveillance par saison et par épisode, historique, suppression (fichiers et exclusion des listes d'import au choix : les demandes
  en cours pour ce titre sont refusées avec le motif saisi et leurs demandeurs prévenus). Ajout d'un titre sans demande, avec
  l'emplacement, le profil, les tags et les saisons surveillées.
- Un service injoignable n'empêche pas l'autre de répondre : il est signalé dans la vue. Sans `ENTRACTE_RADARR_*` ni
  `ENTRACTE_SONARR_*`, ces rubriques ne s'affichent pas.
- Non couvert : changer le dossier d'un titre qui a des fichiers (déplacement), renommer des fichiers, les réglages de Radarr/Sonarr,
  l'état des indexeurs et le client de téléchargement lui-même (voir [Régie](../regie/README.md)).

## Notifications

Acceptation, refus et disponibilité d'une demande : notification à chaque appareil abonné de chaque demandeur, et à personne d'autre.
L'administrateur qui accepte sa propre demande n'est pas prévenu, et un titre disponible dès l'acceptation n'envoie que « disponible ».
Nouvelle demande (pas un rattachement) : notification aux administrateurs qui ont un appareil abonné, sauf l'auteur. Le droit
`entracte:admin` est relu à chaque demande auprès d'aegis (`POST /v1/check/batch`, sans cache) ; aegis injoignable, personne n'est prévenu.
Un toucher ouvre l'administration pour une nouvelle demande, « Mes demandes » sinon.
Abonnements propres à Entracte (`/push/subscription`, `/push/fcm`) : une personne sans accès à Estompe est prévenue. Un abonnement refusé
par le service push (404, 410) est retiré. Seuls les services push connus sont acceptés (`fcm.googleapis.com`, `updates.push.services.mozilla.com`,
`*.notify.windows.com`, `web.push.apple.com`, en https sans port ni IP littérale) ; un abonnement enregistré hors de cette liste est retiré au
premier envoi sans être contacté. Au plus 10 abonnements par personne : le onzième remplace le plus ancien (réabonner un appareil le
rajeunit), pour qu'un changement d'appareil ne soit jamais refusé. Les envois partent en tâche de fond, 8 à la fois au plus : créer, accepter ou refuser une
demande ou la synchronisation du catalogue n'attendent pas les services push, dont le corps des réponses n'est jamais journalisé. Les clés VAPID et le compte Firebase sont ceux d'Estompe, variables communes
(`VAPID_*`, `FCM_SERVICE_ACCOUNT`) : un navigateur n'a qu'un abonnement push par application, que l'app enregistre
auprès des deux API, et l'app Android réutilise son jeton FCM. L'app Windows n'a pas de push : elle lit `GET /notifications` et affiche
elle-même les nouvelles.

## Salon cinéma d'Estompe

Estompe garde la séance (salon `cinema`, pilotée par l'hôte, évènement `cinema.state`) et vérifie le titre par
`GET /internal/titles/{id}?sub=` (jeton `ENTRACTE_SERVICE_TOKEN`, lu par les deux ; côté Estompe, Entracte est joint par `ENTRACTE_INTERNE_URL`) : titre
jouable, durée, épisodes suivants et droit d'accès de l'hôte. Chaque participant ouvre son propre flux auprès d'Entracte (qualité, piste et
sous-titres à lui) ; seule la position est synchronisée, et sa progression est enregistrée comme en lecture seule.

## Activité

Rubrique « Activité » de l'administration (`/admin/activity/…`, voir [`openapi.yaml`](openapi.yaml)), rafraîchie toutes les 5 s tant que la page est visible.
Code et tests : `api/entracte/src/activite.rs`, `web/estompe/src/sections/entracte/EntracteActivite.svelte`.

- **Charge** : processeur de la machine (mesuré sur 250 ms dans `/proc/stat`), charge moyenne, mémoire (`/proc/meminfo`), limites cgroup v2 du
  conteneur (`cpu.max`, `memory.max`), et place des disques des médias et du transcodage (`df`). Dans le conteneur, `/proc/stat`
  et `/proc/meminfo` donnent les chiffres de la machine : rien à monter. Jauge orange à 75 %, rouge à 90 %.
- **En cours** : chaque transcodage de lecture (titre, palier, lecteurs, seconde produite, CPU et mémoire de son ffmpeg lus dans `/proc/<pid>`),
  et les lectures directes, sans ffmpeg. Le CPU d'un processus est en pour cent d'un cœur (plus de 100 sur plusieurs cœurs). Rappel des réglages
  qui bornent la charge : `ENTRACTE_MAX_TRANSCODAGES`, `ENTRACTE_TRANSCODE_THREADS` (voir [transcodage.md](transcodage.md#charge-du-processeur)).
  Un téléchargement ne lance aucun ffmpeg (fichier original servi tel quel, voir [telechargements.md](telechargements.md)) et n'apparaît pas ici.
- **Arrêter** un transcodage : ffmpeg est arrêté, ses segments supprimés et les lectures qui le lisaient fermées (le lecteur reçoit 401).
- **Utilisateurs** : table `activite`, une ligne par personne (nom tel que donné par la passerelle, première et dernière activité, requêtes,
  ouvertures de lecture, demandes de téléchargement). Chaque requête authentifiée la met à jour, écrite au plus une fois par minute et par
  personne (au plus une minute de requêtes perdue à l'arrêt). Active : vue dans les 5 dernières minutes. Une personne absente depuis 90 jours
  est retirée (ménage horaire).
- **Historique** : table `telechargements`, une ligne par lien de téléchargement demandé (personne, titre, taille, date), les plus récents d'abord,
  filtrables par personne, gardés 90 jours (ménage horaire). Les préparations d'avant le passage au fichier original ne sont pas reprises.
- Les transcodages de lecture ne sont pas historisés : ils vivent en mémoire et disparaissent à leur arrêt (le journal d'Entracte garde une
  ligne par transcodage arrêté). Aucun chemin de fichier n'est renvoyé.

## Actions manuelles

- `plbls.fr-infra` : base `entracte` sur `postgres-main` (`CREATE DATABASE entracte OWNER plbls;`, propriétaire : l'utilisateur commun `DATABASE_USER`), sous-domaine
  `api.plbls.fr/entracte` et sa route, Radarr et Sonarr joignables depuis la stack (réseau `MEDIAS_NETWORK`), dossier des médias monté en
  lecture seule (`ENTRACTE_MEDIAS`, mêmes chemins que Radarr/Sonarr ou `ENTRACTE_CHEMINS`), périphérique de transcodage ([transcodage.md](transcodage.md)).
- Vault, `secret/entracte` : `AEGIS_TOKEN_ENTRACTE`, `ENTRACTE_STREAM_SECRET`, `ENTRACTE_SERVICE_TOKEN`,
  `ENTRACTE_RADARR_API_KEY`, `ENTRACTE_SONARR_API_KEY`, `ENTRACTE_TMDB_API_KEY`.
- aegis : rien à déclarer (il lit `AEGIS_TOKEN_ENTRACTE` comme application `entracte`), puis les permissions aux comptes.
- Radarr et Sonarr : webhook vers `https://api.plbls.fr/entracte/webhooks/radarr` (ou `/webhooks/sonarr`), jeton en mot de passe (facultatif).
- Front : `ENTRACTE_PUBLIC_URL` de `plbls.env`, lu au démarrage de `web` et au build des apps natives (une variable de la stack l'emporte pour le web, `VITE_ENTRACTE_URL` pour les apps).

## Version

Composant `entracte` : version montée à chaque livraison (`entracte` dans `.version`, recopiée dans le `Cargo.toml` d'`api/entracte` par la PR de version, voir `docs/estompe/AGENTS.md`), tag `entracte-vX.Y.Z` (image `ghcr.io/plblsfr/entracte`, `:edge` sur `main`).
La section de l'app suit les versions de l'app (`estompe-app-v*`).
