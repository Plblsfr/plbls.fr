# Cargo : un `.cargo/config.toml` de sous-dossier est ignoré

- **Symptôme** : Un réglage placé dans `api/estompe/.cargo/config.toml` n'a aucun effet.
- **Cause** : Cargo lit ce fichier depuis le dossier courant et ses parents, jamais depuis `--manifest-path`.
- **À faire** : Lancer cargo depuis la racine et y placer la configuration.
