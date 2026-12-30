# Entracte : la lecture gèle sans message

- **Symptôme** : En préchargement « Long » ou « Tout le film », l'image s'arrête. Pause et lecture n'y changent rien.
- **Cause** : Un `fetch` de segment sans délai maximal attendait pour toujours.
- **À faire** : Toute requête réseau du lecteur a un délai et une relance.
- **Où** : `avance.ts`, PR 876
