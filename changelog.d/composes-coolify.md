- [x] Composes acceptés par Coolify, sans variable dans les volumes ni les réseaux. Noms des réseaux et des volumes, dossiers du serveur et chemins des conteneurs y sont écrits en clair. Non vérifié : déploiement réel.

## Note
Rien

## Déploiement
- Avant : entracte-api, retirer `ENTRACTE_MEDIAS` de Coolify s'il vaut autre chose que `/srv/media`
- Avant : si `VALHALLA_VOLUME` est posée dans Coolify avec un autre nom que `valhalla-data`, ne pas recopier valhalla ni escale-api
- Après : retirer les variables devenues inutiles, si elles existent
  ```
  PROXY_NETWORK MEDIAS_NETWORK MEDIAS_DOSSIER MEDIAS_VOLUMES CROSS_SEED_DOSSIER POSTGRES_DONNEES REDIS_VOLUME VALHALLA_VOLUME
  ```
