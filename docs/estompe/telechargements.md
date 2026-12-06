# Téléchargements

Tout fichier qu'Estompe enregistre sur l'appareil passe par `telecharger()` (`web/estompe/src/lib/telechargements.svelte.ts`) : pièces jointes,
messages vocaux, images et vidéos de la visionneuse, films et épisodes d'Entracte, exports (journal de debug, notes de Griffon, données de Sablier,
traces GPX d'Escale, logs d'un signalement, mesures de l'app Windows). Aucun composant ne crée plus de lien `<a download>` lui-même.

## Emplacement

- Réglage **Paramètres › Application › Téléchargements** : « Demander où enregistrer chaque fichier ». Activé par défaut sur ordinateur (fenêtre
  « Enregistrer sous » à chaque fichier), désactivé par défaut sur téléphone (`telephone` de la plateforme). Le réglage n'est gardé que s'il diffère
  du défaut de la plateforme (`prefs.telechargementDemander`, `null` sinon).
- Sans fenêtre, le fichier va dans le dossier choisi dans ce même réglage (`prefs.telechargementDossier`), sinon dans le dossier de téléchargement
  du système. Un fichier existant n'est jamais remplacé : « nom (1).ext ».
- Chaque plateforme fournit un `EnregistrementDriver` (`platform.enregistrement`, `web/estompe/src/lib/platform.ts`) :

| Plateforme | Fenêtre d'enregistrement | Dossier par défaut | Transfert |
|---|---|---|---|
| Web, PWA (`plateforme/src/enregistrement.ts`) | `showSaveFilePicker` (Chromium sur ordinateur) | non : le navigateur décide | `fetch` écrit dans le fichier choisi ; sans fenêtre, en mémoire jusqu'à 512 Mo puis confié au navigateur, au-delà confié directement |
| Windows (`windows/src/enregistrement.ts`, `src-tauri/src/telechargements.rs`) | `IFileSaveDialog` | `IFileOpenDialog` (dossiers) | Rust (`estompe-core`, `telechargements.rs`) |
| Android (`android/src/telechargements.ts`, `Telechargements.kt`) | `ACTION_CREATE_DOCUMENT` | `ACTION_OPEN_DOCUMENT_TREE` (permission gardée) | `DownloadManager` vers « Download » sans dossier choisi, sinon flux écrit par l'app |

Un navigateur sans `showSaveFilePicker` (Firefox, Safari, mobiles) n'affiche pas l'interrupteur : il enregistre selon ses propres réglages.

## Temps de téléchargement

- Pendant le transfert, un panneau (`TelechargementsEnCours.svelte`, en bas à gauche) montre chaque fichier : quantité reçue, débit, temps restant
  estimé (débit lissé, mesuré toutes les 500 ms au moins) et un bouton d'annulation.
- À la fin, une notification donne la durée : « Film.mkv téléchargé en 3 min 12 s » (le temps passé dans la fenêtre d'enregistrement ne compte pas).
- Android affiche aussi une notification système (canal « Téléchargements ») : avancement et temps restant pour un flux écrit par l'app (celle du
  `DownloadManager` sinon), puis « Téléchargé en … », qui ouvre le fichier.
- Un transfert confié au navigateur sans suivi possible (`confie`) annonce seulement son départ.

## Windows : commandes Rust

- `telechargement_destination(nom, demander, dossier)` : ouvre la fenêtre ou calcule un chemin libre, et réserve la destination sous un identifiant à usage unique.
  `telechargement_lancer(id, url)` (HTTP ou HTTPS seulement, évènements `telechargement` toutes les 250 ms) et `telechargement_ecrire` (octets bruts,
  en-tête `x-telechargement`) n'écrivent qu'à une destination réservée : la webview ne peut pas désigner un chemin arbitraire.
- Le fichier s'écrit d'abord en `nom.partiel`, renommé à la fin ; il est supprimé en cas d'erreur ou d'annulation.
- Les pièces jointes passent par un lien signé (`api.fileDownloadUrl`, `?t=`) : Rust n'a ni cookie ni en-tête `Authorization`.
