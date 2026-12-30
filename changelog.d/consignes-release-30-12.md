- [x] Consignes de déploiement du 30 décembre complétées. `auth-gateway` passe avant Tanière, dont le verrou a besoin de sa nouvelle version, et les bases sont sauvegardées avant tout.

## Note
Rien

## Déploiement
- Avant : sauvegarder PostgreSQL
- Avant : déployer `auth-gateway` avant Tanière, malgré l'ordre plus bas : l'ancienne version ne sait pas ouvrir le verrou de Tanière
