# Lecteur : les sous-titres passent sous les commandes

- **Symptôme** : Les sous-titres sont cachés quand la barre est visible.
- **Cause** : Le navigateur les dessine tout en bas de la vidéo.
- **À faire** : Remonter `::-webkit-media-text-track-container` tant que la barre est visible.
