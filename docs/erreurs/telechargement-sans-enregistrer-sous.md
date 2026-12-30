# App : un fichier s'enregistre sans rien demander

- **Symptôme** : Ni « Enregistrer sous », ni dossier par défaut.
- **Cause** : Le composant utilisait `<a download>` ou `URL.createObjectURL`.
- **À faire** : Toujours passer par `telecharger()`.
- **Où** : [`telechargements.md`](../estompe/telechargements.md)
