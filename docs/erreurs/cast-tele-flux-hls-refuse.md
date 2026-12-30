# Télé : une vidéo ne se diffuse pas ou repart de zéro

- **Symptôme** : La diffusion n'est pas proposée, échoue, ou reprend au début.
- **Cause** : Une source MSE (hls.js) ne se diffuse pas. La télé lit l'URL elle-même, sans cookie ni en-tête. Le lecteur natif ne se déplace pas dans une playlist sans `ENDLIST`.
- **À faire** : Rouvrir un flux à la position en cours dans le lecteur natif, avant `prompt()`, qui exige un geste récent. Servir le flux en CORS, avec son droit dans l'URL. Utiliser `video.remote`, jamais le SDK Google Cast (`script-src 'self'`).
- **Où** : [`docs/entracte/transcodage.md`](../entracte/transcodage.md)
