# Téléchargements

Avec `entracte:download` (en plus d'`entracte:access`), un film ou un épisode se télécharge **tel qu'il est sur le serveur** : même fichier,
même conteneur, mêmes pistes audio et sous-titres intégrés, extension d'origine. Rien n'est réencodé ni préparé, aucun ffmpeg ne tourne :
le téléchargement commence aussitôt et ne coûte que le transfert. Le fichier appartient ensuite à la personne, qui le lit avec le lecteur
de son choix (VLC, mpv…). Il n'y a pas de lecture hors ligne dans l'app. Routes : [`openapi.yaml`](openapi.yaml) (`/titles/{id}/download`, `/download/{jeton}`).

## Côté serveur

- `POST /titles/{id}/download` vérifie l'accès au titre et renvoie un lien signé vers son fichier source (le plus gros s'il y en a plusieurs),
  le nom proposé (« Titre (année).ext », ou « Série - S01E02 - Titre.ext ») et la taille. Chaque demande est notée dans la table `telechargements`
  (personne, titre, taille, date ; historique de la rubrique Activité, gardé 90 jours) et comptée dans l'activité de la personne.
- `GET /download/{jeton}` sert le fichier source en `application/octet-stream`, en pièce jointe à ce nom, avec les requêtes `Range` (reprise
  d'un transfert interrompu).
- **Liens** : signés par `ENTRACTE_STREAM_SECRET`, liés à la personne et au titre, valables 48 h, revérifiés contre `entracte:download` et
  l'accès au titre à chaque requête. Un lien ouvert avec la session d'une autre personne est refusé.
- Aucune configuration ni aucun volume propre aux téléchargements. La migration `0009_sans_preparations` retire l'ancienne table `preparations`.

## Côté app

- Fiche d'un titre et de chaque épisode : bouton « Télécharger », qui affiche le nom du fichier, son format et sa taille, puis lance le téléchargement.
- Web, PWA et Windows : un lien en pièce jointe, enregistré par le navigateur ou la webview dans son dossier de téléchargements.
- Android : `platform.telecharger` passe le lien au gestionnaire de téléchargements du système (`Telechargements.kt`, `DownloadManager`), qui écrit
  dans le dossier public « Download », affiche sa propre notification de progression et continue app fermée. Avant Android 10, l'accès au stockage
  est demandé au premier téléchargement.
- Au démarrage d'Entracte, l'app efface une fois les restes de l'ancien hors-ligne : dossier `entracte-hors-ligne` de l'espace privé du navigateur (OPFS)
  et clés `entracte.telechargements` de `localStorage`.
