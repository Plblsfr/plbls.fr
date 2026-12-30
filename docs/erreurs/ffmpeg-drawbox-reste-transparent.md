# FFmpeg : `drawbox` ne dessine rien sur un fond transparent

- **Symptôme** : La forme reste invisible.
- **Cause** : `drawbox` mélange la couleur sans rendre le pixel opaque.
- **À faire** : Ajouter `replace=1`.
