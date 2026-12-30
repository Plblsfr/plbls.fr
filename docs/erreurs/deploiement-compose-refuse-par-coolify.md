# Coolify refuse un compose valide pour Docker

- **Symptôme** : « Invalid Docker volume definition » ou « Invalid Docker Compose network name » à l'enregistrement du compose.
- **Cause** : Coolify n'accepte ni variable dans un chemin de conteneur, ni `${VAR:?message}` dans un volume ou un nom de réseau.
- **À faire** : chemin de conteneur et réseau en clair ; nom de volume en `${VAR}` ; dossier du serveur en montage long `type: bind`, source `${VAR}`.
- **Contrôle** : `scripts/compose-variables.test.mjs`.
- **Où** : `deploy/{socle,medias,applis}/*.yml`
