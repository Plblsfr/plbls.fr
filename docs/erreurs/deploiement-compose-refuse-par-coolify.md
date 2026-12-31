# Coolify refuse un compose valide pour Docker

- **Symptôme** : « Invalid Docker volume definition » ou « Invalid Docker Compose network name » à l'enregistrement du compose.
- **Cause** : Coolify n'accepte ni variable dans un chemin de conteneur, ni `${VAR:?message}` dans un volume ou un nom de réseau.
- **À faire** : aucune variable dans un réseau ni dans un volume : noms, dossiers du serveur et chemins de conteneur en clair.
- **Contrôle** : `scripts/compose-variables.test.mjs`.
- **Où** : `deploy/{socle,medias,applis}/*.yml`
