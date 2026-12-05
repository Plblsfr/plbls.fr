# Téléchargements hors ligne

Avec `entracte:download` (en plus d'`entracte:access`), un film ou un épisode se télécharge pour être regardé sans connexion, dans l'app
(web et PWA, Windows, Android ; d'abord pensé pour Android). Routes : [`openapi.yaml`](openapi.yaml) (`/titles/{id}/download`, `/downloads/…`, `/download/{jeton}`).

## Côté serveur

- **Préparation** : un MP4 par fichier source, palier (`original`, `1080p`, `720p`, `480p`) et piste audio, partagé par tous ceux qui le demandent.
  La vidéo est réencodée en H.264 au palier (repli sur le CPU si l'accélération matérielle échoue, voir [transcodage.md](transcodage.md)), ou recopiée
  en « Originale » si l'appareil la décode ; l'audio passe en AAC stéréo ; `+faststart` pour une lecture immédiate. Le fichier est écrit en `.part`, puis renommé.
- **File** : table `preparations`, prise par `ENTRACTE_TELECHARGEMENTS_PREPARATIONS` travailleurs (1 par défaut, `FOR UPDATE SKIP LOCKED`), à la
  priorité `ENTRACTE_TELECHARGEMENTS_NICE` (10). Au démarrage, une préparation restée « en cours » repart dans la file. Une préparation en échec,
  ou dont la source a changé (taille ou date), est relancée à la demande suivante.
- **Place** : dossier `ENTRACTE_TELECHARGEMENTS_DIR` (volume `entracte-telechargements`), plafonné à `ENTRACTE_TELECHARGEMENTS_MAX_GO` (50) ; au-delà, les
  fichiers les moins récemment servis sont retirés, sauf ceux servis depuis moins de 6 h. Un fichier sans ligne en base est supprimé toutes les 10 minutes.
- **Liens** : signés par `ENTRACTE_STREAM_SECRET`, liés à la personne et à la préparation, valables 48 h, revérifiés contre `entracte:download` à
  chaque requête ; requêtes `Range` acceptées pour reprendre un transfert interrompu.

## Côté app

- Fiche d'un titre : bouton « Télécharger » (choix de la qualité avec la taille estimée, de la piste audio, et des autres épisodes de la saison) ;
  rubrique « Téléchargements » de la section films, visible avec la permission ou tant qu'un téléchargement reste sur l'appareil.
- « Sur l'ordinateur, en fichier MP4 » (choix « Où ? » de la même fenêtre, ou « Enregistrer sur l'ordinateur » pour un titre déjà téléchargé dans l'app) :
  la même préparation, puis le navigateur enregistre le MP4 dans son dossier de téléchargements (`GET /download/{jeton}?nom=…`, en pièce jointe).
  Le fichier n'est ni suivi ni expiré par Estompe ; la préparation n'est suivie que tant que l'app reste ouverte. Pas proposé sur Android
  (`enregistrementFichier: false` dans la plateforme : la WebView n'enregistre pas de fichier depuis un lien).
- Stockage : espace privé du navigateur (OPFS, dossier `entracte-hors-ligne`), index dans `localStorage` (`entracte.telechargements`). Le transfert
  reprend où il en était (`Range`) ; sous-titres et affiche sont gardés avec le fichier.
- Validité : 30 jours, renouvelés à chaque passage en ligne (`POST /downloads/renew`). Un titre retiré de la bibliothèque est supprimé de
  l'appareil ; sans la permission, tous les téléchargements le sont.
- Hors ligne : si l'app ne joint pas le serveur au démarrage et qu'un téléchargement est lisible, elle s'ouvre sur « Hors ligne » (liste et lecteur),
  et repart normalement au retour du réseau.
- Progression : la position est gardée sur l'appareil et envoyée au retour en ligne (« vu » compris). Le temps regardé hors ligne n'est pas
  crédité (badges, Sablier) : il est mesuré par le serveur pendant la lecture en ligne.
- Android : un service au premier plan (`DownloadService`, type `dataSync`, notification de progression) garde l'app active pendant le transfert,
  écran éteint ou app en arrière-plan. Le transfert s'arrête si l'app est fermée (balayée) et reprend à l'ouverture suivante ; Android limite ce type de
  service à 6 h par jour.
