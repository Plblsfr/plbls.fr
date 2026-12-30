# Lecteur : le rond de chargement reste alors que le film avance

- **Symptôme** : L'image avance, l'interface croit que la vidéo charge.
- **Cause** : Une piste de sous-titres active et pas encore reçue fige `readyState` et `currentTime`.
- **À faire** : Activer la piste à `canplay`, pas à `loadedmetadata`.
- **Où** : PR 891
