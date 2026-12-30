- [x] Composes de PostgreSQL, Keycloak et de la stack média dans le dépôt. Le dossier deploy est rangé par famille : socle, medias, applis, dev. Images épinglées, chemins et secrets en variables. Recyclarr et cross-seed ont leur image, réglages compris. Non vérifié : aucun redéploiement réel.

## Note
Rien

## Déploiement
- Avant : postgres, keycloak et la stack média existent déjà dans Coolify : recopier leur compose, ne pas créer de ressource
- Avant : recopier recyclarr et qbittorrent après publication des images recyclarr et cross-seed, réglages compris
- Avant : dans arr-postgres, renommer POSTGRES_PASSWORD en ARR_POSTGRES_PASSWORD, avec la même valeur
