# Sauvegarde des photos sur Android (Pellicule)

L'app Android envoie toute seule les photos et vidéos du téléphone dans Pellicule. Réglages : Paramètres › Sauvegarde des photos
(page visible quand l'app a été construite avec `PELLICULE_PUBLIC_URL`, lue dans `plbls.env`).

## Fonctionnement

- Code natif : `apps/estompe/android/src-tauri/gen/android/app/src/main/java/fr/plbls/estompe/Pellicule.kt` (réglages, base locale des envois,
  tâche `PelliculeJob`, `Sauvegarde`) et `PelliculeLogique.kt` (règles testées sur JVM par `PelliculeTest`).
- Déclenchement par `JobScheduler`, sans dépendance : une tâche sur les changements de la photothèque (MediaStore), une tâche toutes les heures
  qui survit au redémarrage, et « Sauvegarder maintenant ». Réseau non facturé à l'usage (Wi-Fi) par défaut. Une tâche arrêtée par Android
  reprend plus tard là où le serveur s'est arrêté (`offset` de l'envoi).
- Chaque fichier : empreinte SHA-256 lue en flux, annonce (`POST /uploads` avec l'identifiant du téléphone et celui du fichier dans MediaStore),
  morceaux de 8 Mio, puis `complete`. Un fichier déjà présent n'est pas renvoyé. Les originaux sont lus avec `setRequireOriginal` quand
  `ACCESS_MEDIA_LOCATION` est accordé, pour garder le lieu de prise de vue.
- Dossiers : l'appareil photo (`Camera`) par défaut, les autres au choix.
- Jeton : le refresh token de `Session` (Keystore), renouvelé à chaque passage et après un `401`.

## Suppressions

- Téléphone → Pellicule : un fichier envoyé qui n'est plus dans MediaStore est signalé (`POST /devices/<téléphone>/removed`). Au-delà de
  50, le serveur répond `409` : notification, puis choix dans les réglages (« Mettre à la corbeille » ou « Les garder »). Rien n'est signalé
  si l'accès aux photos est partiel ou refusé, ni si la photothèque paraît vide.
- Pellicule → téléphone : `GET /sync` donne les fichiers de ce téléphone mis à la corbeille sur le serveur. À l'ouverture de l'app, ils
  partent dans la corbeille d'Android (`createTrashRequest`, Android 11 et plus). Avec l'accès spécial « Gestion des médias »
  (`MANAGE_MEDIA`, Android 12 et plus, bouton dans les réglages), Android ne demande pas de confirmation.

## Raccourci sur l'écran d'accueil

Un appui long sur l'icône Plbls propose « Pellicule » (raccourci statique, `res/xml/shortcuts.xml`), que l'on peut glisser sur l'écran
d'accueil. Paramètres › Sauvegarde des photos › « Ajouter Pellicule à l'écran d'accueil » l'épingle directement (`pelliculeRaccourci()`,
`ShortcutManagerCompat.requestPinShortcut`). Le raccourci ouvre l'app avec l'extra `open` = `/#/pellicule`, comme une notification.
La PWA déclare le même raccourci dans son manifeste (`web/estompe/vite.config.ts`).
