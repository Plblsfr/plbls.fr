# Téléchargements

Avec `entracte:download`, on télécharge **le fichier tel qu'il est sur le serveur**. Rien n'est réencodé. Il n'y a pas de lecture hors ligne dans l'app.

```mermaid
sequenceDiagram
  participant A as App
  participant E as Entracte
  A->>E: POST /titles/{id}/download
  E-->>A: lien signé, nom et taille
  A->>E: GET /download/{jeton} (reprise possible avec Range)
  E-->>A: fichier d'origine
```

- Le lien vaut 48 heures. Il est lié à la personne et au titre, et ses droits sont revérifiés à chaque requête.
- Chaque demande reste 90 jours dans l'historique d'activité.
- L'enregistrement sur l'appareil suit le [fonctionnement commun](../estompe/telechargements.md).
