# App Windows : `libx264` ou `ffprobe` introuvable

- **Symptôme** : Une commande FFmpeg marche en local et échoue dans l'app.
- **Cause** : Le FFmpeg embarqué est un build LGPL, sans `libx264`, sans `ffprobe` et sans `-filter_complex_script`.
- **À faire** : Encoder avec `libopenh264` en dernier recours, lire les flux dans la sortie de `ffmpeg -i`, garder le graphe assez court pour la ligne de commande de Windows.
