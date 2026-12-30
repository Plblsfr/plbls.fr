# Entracte : la lecture ou les sous-titres sont décalés après une reprise

- **Symptôme** : Le temps affiché ne correspond pas à l'image.
- **Cause** : Avec `-c:v copy`, `ffmpeg -ss` part d'une image clé, pas de la position demandée.

```text
demandé 125 s ──▶ image clé 120 s ──▶ offset = 120 (et non 125)
```

- **À faire** : Prendre pour `offset` l'image clé réellement servie (`ffprobe::depart_de_copie`) et ramener les sous-titres au temps du lecteur (`shiftCues`). Vérifier sur l'image, pas sur le temps affiché.
