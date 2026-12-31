# Entracte

Films et séries, avec leurs propres droits : on peut avoir Entracte sans la messagerie. Logo : [`logo/`](logo).

```mermaid
flowchart LR
  R[Radarr et Sonarr] -->|catalogue, webhooks| E[entracte-api]
  T[TMDB] -->|fiches, images| E
  M[(Fichiers vidéo)] --> E
  E -->|ffmpeg| L[Lecteur : web, apps, télé]
  L -->|position toutes les 15 s| E
  E -->|évènements| S[Sablier]
  ES[Salon cinéma d'Estompe] <-->|titres et droits| E
  E -->|envoi d'une demande| R
```

| Où | Quoi |
|---|---|
| [`api/entracte`](../../api/entracte/README.md) | API Rust, base `entracte` |
| [`openapi.yaml`](openapi.yaml) | routes et réponses, vérifiées par un test |
| [`transcodage.md`](transcodage.md) | lecture, HLS, charge du serveur, télé |
| [`telechargements.md`](telechargements.md) | téléchargement du fichier original |
| `web/apps/entracte` | interface |
| `web/taniere/src/sections/entracte` | administration, dans [Tanière](../taniere/README.md) |

## Appli Android : un lecteur vide

L'appli Android ne contient aucune adresse d'Entracte. Chacun saisit celle de son serveur ; le site et les applis d'ordinateur gardent celle de `plbls.env`.

```mermaid
flowchart TD
  A[Adresse saisie, https obligatoire] --> B["GET /connexion : adresse des comptes"]
  B --> C{Même origine que Plbls ?}
  C -->|oui| D[Session Plbls, rien de plus à faire]
  C -->|non| E{Il réclame un compte Plbls ?}
  E -->|oui| F[Refusé]
  E -->|non| G[Connexion chez lui, session rangée à part]
```

- Un autre serveur ne reçoit ni le jeton, ni les cookies, ni les en-têtes de Plbls (`isoler`, dans `web/socle/http.ts`), ni le jeton de notification du téléphone. Son refus ne déconnecte pas de Plbls.
- La réponse de connexion doit porter `iss`, égal à l'adresse annoncée : sans cela, un serveur malveillant pourrait récupérer un code destiné à Plbls.
- Le Keycloak de ce serveur a un client public `plbls-android` avec la redirection `fr.plbls.estompe:/callback`, et `https://tauri.localhost` est dans `ENTRACTE_ALLOWED_ORIGINS`.

## Permissions

| Permission | Ouvre |
|---|---|
| `entracte:access` | bibliothèque, lecture, historique, notifications |
| `entracte:request` | demander un titre absent |
| `entracte:download` | télécharger le fichier original |
| `entracte:admin` | notification de chaque nouvelle demande, demandes en attente sans limite |

## Catalogue

- Seuls les fichiers connus de Radarr et Sonarr entrent. Une série sans identifiant TMDB est écartée, avec sa raison.
- Un titre dont le fichier disparaît reste, marqué « absent », avec son historique.
- Radarr, Sonarr, TMDB ou stockage injoignable : **rien n'est retiré**, l'erreur s'affiche dans l'administration.
- Un fichier peut contenir plusieurs épisodes. Toute lecture passe par la vue `fichiers_titres`.
- Un chemin doit rester sous `ENTRACTE_MEDIAS`, liens symboliques résolus.
- Aucune réponse publique ne contient de chemin ni d'identifiant Radarr ou Sonarr. Les images viennent du cache d'Entracte.
- Mentionner « Données et images fournies par TMDB » : c'est une condition d'utilisation.

## Vu, regardé, badge

Trois notions à ne pas confondre :

| Notion | Condition | Effet |
|---|---|---|
| **Marqué vu** | à la main | le titre sort de « Reprendre », rien d'autre |
| **Vu** | position à 90 %, ou au début du générique | historique, statistiques |
| **Regardé** | 90 % du temps réellement passé | badge du film, de la saison, de la série |

- Le temps regardé est mesuré par le serveur : le plus petit entre l'heure écoulée et l'avancée. Avancer à la main ne compte pas, plus de 45 secondes de silence non plus.
- « Passer l'intro » et « Épisode suivant » créditent le passage sauté.
- Un badge n'est jamais retiré, même si la saison gagne des épisodes. Il est privé jusqu'à ce que la personne le partage.
- Un titre commencé et laissé 30 jours est compté comme abandonné, une seule fois.

## Statistiques (Sablier)

Les évènements `entracte.*` partent vers [Sablier](../sablier/README.md) sans jamais bloquer une requête. Pour l'historique, une seule fois :

```sh
docker exec <conteneur entracte-api> /app/entracte importer-sablier
```

Relancer la commande ne recompte pas ce qu'elle a déjà importé. Un titre commencé depuis serait, lui, compté deux fois.

## Intros

```mermaid
flowchart LR
  A[Son du début et de la fin de chaque épisode] --> B[Empreintes]
  B --> C[Comparaison deux à deux dans la saison]
  C --> D{60 % des paires d'accord ?}
  D -->|oui| E[Bornes retenues]
  D -->|non| F[Rattrapage : petit groupe, puis passages déjà connus]
  F -->|générique toujours absent| G[Générique estimé d'après la saison]
```

- Une intro n'est jamais estimée : sa place change trop d'un épisode à l'autre.
- Mode `manuel` par défaut, `automatique` pour analyser après chaque synchronisation.
- Un fichier remplacé perd ses bornes. Une saison sans résultat n'est relancée que si un fichier change, ou à la main.
- Réglages : `ENTRACTE_INTRO_*` et `ENTRACTE_GENERIQUE_*`. Essai sans base ni écriture :

```sh
docker exec <conteneur entracte-api> /app/entracte analyser-intro "/srv/media/<série>/<saison>"
```

## Demandes

```mermaid
stateDiagram-v2
  [*] --> en_attente
  en_attente --> refusee : motif obligatoire
  en_attente --> acceptee : envoi à Radarr ou Sonarr
  acceptee --> disponible : tous les fichiers demandés sont là
```

- Demander un titre déjà demandé rattache la personne : elle sera prévenue aussi. 20 demandes en attente par personne au plus.
- Un titre ajouté sans les tags habituels peut n'être cherché par aucun indexeur. L'écran propose donc les réglages les plus courants de la bibliothèque.
- Le dossier d'un titre qui a déjà des fichiers n'est jamais changé : Radarr ou Sonarr les perdrait de vue.
- Une faute de frappe est rattrapée par TVmaze, qui ne reçoit que le texte cherché.

L'administration est la page « Entracte » de Tanière : les routes `/admin/…` n'acceptent que son jeton. Elle couvre l'usage courant de Radarr et Sonarr : recherche, téléchargements bloqués, manquants, liste noire. Leurs réglages restent dans leurs interfaces ou dans [Régie](../regie/README.md).

## Notifications

Chaque demandeur est prévenu, et les administrateurs pour une nouvelle demande. Les abonnements sont propres à Entracte : ils marchent sans Estompe. Clés : `VAPID_*` et `FCM_SERVICE_ACCOUNT`, communes avec Estompe.

## Salon cinéma

Estompe demande les titres et vérifie les droits de serveur à serveur (`ENTRACTE_SERVICE_TOKEN`). Il ne sert aucune vidéo. Voir [l'attente commune](transcodage.md#salon-cinéma).

## Mise en service

1. Base `entracte`, dossier des médias monté en lecture seule, Radarr et Sonarr joignables.
2. Vault, `secret/entracte` : `AEGIS_TOKEN_ENTRACTE`, `ENTRACTE_STREAM_SECRET`, `ENTRACTE_SERVICE_TOKEN`, clés de Radarr, Sonarr et TMDB. `TANIERE_TOKEN` (`secret/commun`) pour l'administration.
3. Webhooks de Radarr et Sonarr vers `/webhooks/radarr` et `/webhooks/sonarr`, jeton en mot de passe.
4. Donner les permissions dans Tanière.

Variables : [`variables.toml`](../../variables.toml).
