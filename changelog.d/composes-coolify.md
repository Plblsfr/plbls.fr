- [x] Composes acceptés par Coolify. Plus de variable qu'il refuse dans les volumes et les réseaux. Non vérifié : déploiement réel.

## Note
Rien

## Déploiement
- Avant : entracte-api, poser `MEDIAS_DOSSIER` (dossier monté aujourd'hui sur `/srv/media`)
- Avant : entracte-api, retirer `ENTRACTE_MEDIAS` de Coolify s'il vaut autre chose que `/srv/media`
- Après : retirer `PROXY_NETWORK` et `MEDIAS_NETWORK` des ressources Coolify, devenues inutiles
