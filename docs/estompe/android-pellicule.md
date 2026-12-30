# Sauvegarde des photos sur Android

L'app envoie toute seule les photos et vidéos dans [Pellicule](../pellicule/README.md). Réglages : Paramètres › Sauvegarde des photos, page présente si l'app a été construite avec `PELLICULE_PUBLIC_URL`.

```mermaid
flowchart LR
  D[Nouvelle photo, chaque heure, ou à la main] --> J[Tâche Android, en Wi-Fi par défaut]
  J --> H{Déjà dans Pellicule ?}
  H -->|non| E[Envoi par morceaux, avec reprise]
  H -->|oui| R[Rien]
```

| Suppression | Effet |
|---|---|
| Sur le téléphone | corbeille de Pellicule ; au-delà de 50 d'un coup, l'app demande |
| Sur Pellicule | corbeille d'Android à l'ouverture de l'app (Android 11 et plus) ; sans confirmation avec l'accès « Gestion des médias » |

- Rien n'est signalé comme supprimé si l'accès aux photos est partiel, ou si la photothèque paraît vide.
- Le lieu n'est gardé que si `ACCESS_MEDIA_LOCATION` est accordé.
- Un raccourci « Pellicule » s'ajoute à l'écran d'accueil depuis ces réglages.

Code : `Pellicule.kt`, et `PelliculeLogique.kt` pour les règles testées par `PelliculeTest`, dans `apps/estompe/android/src-tauri/gen/android/app/src/main/java/fr/plbls/estompe/`.
