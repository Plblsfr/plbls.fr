# Lecteur : la vidéo ne démarre pas toute seule

- **Symptôme** : Pas de son ou pas de lecture à l'ouverture.
- **Cause** : Le navigateur peut refuser la lecture automatique.
- **À faire** : Ne jamais supposer que `play()` aboutit. Prévoir « Activer le son » (`onAutoplayBlocked`).
