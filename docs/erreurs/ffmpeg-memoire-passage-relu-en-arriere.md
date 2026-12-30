# Clips : la mémoire monte pendant l'export

- **Symptôme** : Un montage qui place la fin d'un clip avant son début consomme beaucoup de mémoire.
- **Cause** : Une entrée FFmpeg ne se relit pas en arrière, ses images s'accumulent.
- **À faire** : Ouvrir une entrée de plus pour ce passage (`planifier`).
